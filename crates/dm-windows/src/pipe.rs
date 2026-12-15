//! The helper pipe (ARCHITECTURE.md 4.2, CONTRACTS.md 17): a message-mode named pipe with
//! overlapped I/O, so that one thread can wait for the next message while another writes.
//! The app creates the server end with an explicit, admin-only DACL; the elevated helper
//! opens the client end with explicit rights and identification-level impersonation only.
//! Each pipe message carries one frame (`frame`).

use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE,
            OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION,
            SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
                GetNamedPipeServerProcessId, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_TYPE_MESSAGE, PIPE_WAIT, SetNamedPipeHandleState,
            },
            Threading::{CreateEventW, INFINITE, WaitForSingleObject},
        },
    },
    core::PCWSTR,
};

use crate::{
    acl::SecurityDescriptor,
    drvlist::win32_code,
    frame::{self, MAX_FRAME_BYTES},
    wide::to_wide,
};

/// The pipe's DACL (ARCHITECTURE.md 4.2): only `BUILTIN\Administrators`, and only
/// `FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES |
/// SYNCHRONIZE` (0x00100183), so an unelevated process of the same user cannot connect, and
/// no client gets `FILE_CREATE_PIPE_INSTANCE`. The `OWNER RIGHTS` entry with no rights takes
/// away the owner's implicit `READ_CONTROL` and `WRITE_DAC`. Protected: nothing inherited.
pub const PIPE_SDDL: &str = "D:P(A;;0x00100183;;;BA)(A;;0x0;;;OW)";

/// The access the helper asks for when it opens the client end. Never `GENERIC_READ` or
/// `GENERIC_WRITE`, which map to rights the DACL does not grant.
pub const CLIENT_ACCESS: u32 = 0x0010_0183;

/// The common prefix of every helper pipe name; a lowercase UUID v4 follows.
pub const PIPE_NAME_PREFIX: &str = r"\\.\pipe\DriverManager-";

/// Buffer sizes of the pipe; messages may be larger and are read in pieces.
const PIPE_BUFFER: u32 = 64 * 1024;
const READ_CHUNK: usize = 64 * 1024;

/// How long a write may wait for the peer to read before it fails.
const WRITE_TIMEOUT: Duration = Duration::from_secs(120);

/// How often a waiting connect checks whether it should stop.
const CONNECT_TICK: Duration = Duration::from_millis(100);

/// Win32 codes this module looks at.
const ERROR_BROKEN_PIPE: u32 = 109;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_PIPE_CONNECTED: u32 = 535;
const ERROR_OPERATION_ABORTED: u32 = 995;
const ERROR_IO_PENDING: u32 = 997;
const ERROR_TIMEOUT: u32 = 1460;

/// `true` for a valid helper pipe name: the prefix and a lowercase UUID v4.
pub fn is_helper_pipe_name(name: &str) -> bool {
    name.strip_prefix(PIPE_NAME_PREFIX).is_some_and(is_uuid_v4)
}

/// `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`
/// (ARCHITECTURE.md 4.3).
pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 36 {
        return false;
    }
    let hex = |c: u8| c.is_ascii_digit() || (b'a'..=b'f').contains(&c);
    b.iter().enumerate().all(|(i, &c)| match i {
        8 | 13 | 18 | 23 => c == b'-',
        14 => c == b'4',
        19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
        _ => hex(c),
    })
}

/// A manual-reset event for one direction of overlapped I/O.
struct Event(OwnedHandle);

impl Event {
    fn new() -> Result<Self, PlatformError> {
        // SAFETY: no security attributes, manual reset, initially not signalled, no name.
        let handle = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
            .map_err(|e| crate::drvlist::platform_error("CreateEventW", &e))?;
        // SAFETY: `handle` is a new event handle that nothing else owns.
        Ok(Self(unsafe { OwnedHandle::from_raw_handle(handle.0) }))
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }
}

/// How one overlapped operation ended.
enum Io {
    /// Completed, with this many bytes.
    Done(u32),
    /// A read got this many bytes of a message that has more.
    MoreData(u32),
    /// The wait ran out and the operation was cancelled before it transferred anything.
    TimedOut,
}

/// One end of a helper pipe.
pub struct MessagePipe {
    handle: OwnedHandle,
    reader: Mutex<Event>,
    writer: Mutex<Event>,
}

impl std::fmt::Debug for MessagePipe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessagePipe").finish_non_exhaustive()
    }
}

impl MessagePipe {
    fn from_handle(handle: HANDLE) -> Result<Self, PlatformError> {
        // SAFETY: `handle` is a new pipe handle that nothing else owns.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        Ok(Self {
            handle,
            reader: Mutex::new(Event::new()?),
            writer: Mutex::new(Event::new()?),
        })
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }

    /// Creates the server end: the first and only instance of `name`, message mode,
    /// remote clients rejected, with the security descriptor `sddl` (production:
    /// [`PIPE_SDDL`]).
    pub(crate) fn create_server(name: &str, sddl: &str) -> Result<Self, PlatformError> {
        let descriptor = SecurityDescriptor::from_sddl(sddl)?;
        let attributes = descriptor.attributes();
        let wide = to_wide(name);
        // SAFETY: `wide` is NUL-terminated; `attributes` points to `descriptor`, which
        // outlives the call; the flags are documented values.
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                Some(&attributes),
            )
        };
        if handle.is_invalid() {
            let e = windows::core::Error::from_thread();
            return Err(crate::drvlist::platform_error("CreateNamedPipeW", &e));
        }
        Self::from_handle(handle)
    }

    /// Waits until a client connects, until `deadline`, or until `stop` returns an error.
    /// `stop` is asked about every 100 ms.
    pub(crate) fn wait_for_client(
        &self,
        deadline: Instant,
        stop: &mut dyn FnMut() -> Result<(), PlatformError>,
    ) -> Result<(), PlatformError> {
        let event = self.reader.lock().unwrap_or_else(PoisonError::into_inner);
        let mut ov = OVERLAPPED {
            hEvent: event.raw(),
            ..Default::default()
        };
        // SAFETY: the handle is a server end; `ov` and its event stay alive and in place
        // until the operation completed or was cancelled and waited for below.
        let started = unsafe { ConnectNamedPipe(self.raw(), Some(&mut ov)) };
        match started {
            Ok(()) => return Ok(()),
            Err(e) if win32_code(&e) == ERROR_PIPE_CONNECTED => return Ok(()),
            Err(e) if win32_code(&e) == ERROR_IO_PENDING => {}
            Err(e) => return Err(crate::drvlist::platform_error("ConnectNamedPipe", &e)),
        }
        loop {
            // SAFETY: the event handle is valid.
            let waited =
                unsafe { WaitForSingleObject(event.raw(), CONNECT_TICK.as_millis() as u32) };
            if waited == WAIT_OBJECT_0 {
                let mut n = 0u32;
                // SAFETY: the operation completed; `ov` is the structure it used.
                return unsafe { GetOverlappedResult(self.raw(), &ov, &mut n, false) }
                    .map_err(|e| crate::drvlist::platform_error("ConnectNamedPipe", &e));
            }
            let reason = if Instant::now() >= deadline {
                Err(PlatformError {
                    api: "ConnectNamedPipe",
                    code: ERROR_TIMEOUT,
                    message: "the helper did not connect in time".into(),
                })
            } else {
                stop()
            };
            if let Err(e) = reason {
                self.cancel_and_wait(&ov);
                return Err(e);
            }
        }
    }

    /// Cancels the pending operation that uses `ov` and waits until it ended, so `ov` and
    /// its buffer can be released.
    fn cancel_and_wait(&self, ov: &OVERLAPPED) {
        // SAFETY: `ov` belongs to an operation on this handle that is still pending or has
        // just completed; cancelling a completed operation fails harmlessly.
        let _ = unsafe { CancelIoEx(self.raw(), Some(ov)) };
        let mut n = 0u32;
        // SAFETY: waits for that operation to finish (completed or aborted); afterwards
        // the system no longer writes to `ov` or its buffer.
        let _ = unsafe { GetOverlappedResult(self.raw(), ov, &mut n, true) };
    }

    /// Opens the client end of `name`, as the elevated helper does (ARCHITECTURE.md 4.2
    /// step 5): explicit rights only, no sharing, identification-level impersonation, then
    /// message read mode.
    pub fn connect_client(name: &str) -> Result<Self, PlatformError> {
        let wide = to_wide(name);
        // SAFETY: `wide` is NUL-terminated and outlives the call; no security attributes
        // and no template file.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                CLIENT_ACCESS,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        }
        .map_err(|e| crate::drvlist::platform_error("CreateFileW", &e))?;
        let pipe = Self::from_handle(handle)?;
        let mode = PIPE_READMODE_MESSAGE;
        // SAFETY: the handle is an open pipe client; `mode` outlives the call; the other
        // two values are not changed.
        unsafe { SetNamedPipeHandleState(pipe.raw(), Some(&mode), None, None) }
            .map_err(|e| crate::drvlist::platform_error("SetNamedPipeHandleState", &e))?;
        Ok(pipe)
    }

    /// The process ID of the connected client (server end only).
    pub fn client_process_id(&self) -> Result<u32, PlatformError> {
        let mut pid = 0u32;
        // SAFETY: the handle is a connected pipe; `pid` is a valid out pointer.
        unsafe { GetNamedPipeClientProcessId(self.raw(), &mut pid) }
            .map_err(|e| crate::drvlist::platform_error("GetNamedPipeClientProcessId", &e))?;
        Ok(pid)
    }

    /// The process ID of the server (from the client end; [unverified] in the docs, which
    /// mention the server end only; the Phase 4 test checks it).
    pub fn server_process_id(&self) -> Result<u32, PlatformError> {
        let mut pid = 0u32;
        // SAFETY: the handle is an open pipe; `pid` is a valid out pointer.
        unsafe { GetNamedPipeServerProcessId(self.raw(), &mut pid) }
            .map_err(|e| crate::drvlist::platform_error("GetNamedPipeServerProcessId", &e))?;
        Ok(pid)
    }

    /// Runs one overlapped operation that `start` begins with the given `OVERLAPPED`,
    /// waiting at most `wait` (`None`: no limit).
    fn overlapped(
        &self,
        api: &'static str,
        event: &Event,
        wait: Option<Duration>,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> Result<Io, PlatformError> {
        let mut ov = OVERLAPPED {
            hEvent: event.raw(),
            ..Default::default()
        };
        let result = |r: windows::core::Result<()>, n: u32| match r {
            Ok(()) => Ok(Io::Done(n)),
            Err(e) if win32_code(&e) == ERROR_MORE_DATA => Ok(Io::MoreData(n)),
            Err(e) => Err(crate::drvlist::platform_error(api, &e)),
        };
        match start(&mut ov) {
            Ok(()) => {}
            Err(e) if win32_code(&e) == ERROR_IO_PENDING => {}
            Err(e) if win32_code(&e) == ERROR_MORE_DATA => {}
            Err(e) => return Err(crate::drvlist::platform_error(api, &e)),
        }
        let ms = wait.map_or(INFINITE, |d| {
            u32::try_from(d.as_millis()).unwrap_or(INFINITE - 1)
        });
        // SAFETY: the event handle is valid.
        let waited = unsafe { WaitForSingleObject(event.raw(), ms) };
        let mut n = 0u32;
        if waited == WAIT_TIMEOUT {
            // SAFETY: `ov` belongs to the operation just started on this handle.
            let _ = unsafe { CancelIoEx(self.raw(), Some(&ov)) };
            // SAFETY: waits for the operation to finish, completed or aborted, so the
            // system no longer touches `ov` or the buffer after this.
            let r = unsafe { GetOverlappedResult(self.raw(), &ov, &mut n, true) };
            return match r {
                Err(e) if win32_code(&e) == ERROR_OPERATION_ABORTED => Ok(Io::TimedOut),
                other => result(other, n),
            };
        }
        // SAFETY: the operation completed (the event is signalled) or the wait failed; in
        // both cases waiting for the result keeps `ov` valid until the system is done.
        let r = unsafe { GetOverlappedResult(self.raw(), &ov, &mut n, true) };
        result(r, n)
    }

    /// Reads one whole pipe message. `Ok(None)` when no message started within `timeout`.
    /// A message larger than one frame may be (`MAX_FRAME_BYTES`) fails.
    pub fn read_message(
        &self,
        timeout: Option<Duration>,
    ) -> Result<Option<Vec<u8>>, PlatformError> {
        let event = self.reader.lock().unwrap_or_else(PoisonError::into_inner);
        let mut message = Vec::new();
        let mut chunk = vec![0u8; READ_CHUNK];
        let mut wait = timeout;
        loop {
            let io = self.overlapped("ReadFile", &event, wait, |ov| {
                // SAFETY: `chunk` stays alive and unmoved until `overlapped` returned,
                // which waits for the operation to end; `ov` is the structure it owns.
                unsafe { ReadFile(self.raw(), Some(&mut chunk), None, Some(ov)) }
            })?;
            match io {
                Io::TimedOut if message.is_empty() => return Ok(None),
                Io::TimedOut => {
                    return Err(PlatformError {
                        api: "ReadFile",
                        code: ERROR_TIMEOUT,
                        message: "the rest of a message did not arrive".into(),
                    });
                }
                Io::Done(n) => {
                    message.extend_from_slice(&chunk[..n as usize]);
                    return Ok(Some(message));
                }
                Io::MoreData(n) => {
                    message.extend_from_slice(&chunk[..n as usize]);
                    if message.len() > MAX_FRAME_BYTES {
                        return Err(PlatformError {
                            api: "ReadFile",
                            code: frame::ERROR_INVALID_DATA,
                            message: format!("message exceeds {MAX_FRAME_BYTES} bytes"),
                        });
                    }
                    // The rest of the message is already in the pipe.
                    wait = Some(WRITE_TIMEOUT);
                }
            }
        }
    }

    /// Writes one whole pipe message (one frame), waiting at most two minutes for the
    /// peer to take it.
    pub fn write_message(&self, message: &[u8]) -> Result<(), PlatformError> {
        if message.len() > MAX_FRAME_BYTES {
            return Err(PlatformError {
                api: "WriteFile",
                code: frame::ERROR_INVALID_DATA,
                message: format!("message exceeds {MAX_FRAME_BYTES} bytes"),
            });
        }
        let event = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        let io = self.overlapped("WriteFile", &event, Some(WRITE_TIMEOUT), |ov| {
            // SAFETY: `message` outlives `overlapped`, which waits for the operation to
            // end; `ov` is the structure it owns.
            unsafe { WriteFile(self.raw(), Some(message), None, Some(ov)) }
        })?;
        match io {
            Io::Done(n) if n as usize == message.len() => Ok(()),
            Io::Done(n) | Io::MoreData(n) => Err(PlatformError {
                api: "WriteFile",
                code: ERROR_BROKEN_PIPE,
                message: format!("wrote {n} of {} bytes", message.len()),
            }),
            Io::TimedOut => Err(PlatformError {
                api: "WriteFile",
                code: ERROR_TIMEOUT,
                message: "the peer did not read the message in time".into(),
            }),
        }
    }

    /// Serializes `value` into one frame and writes it.
    pub fn send_json<T: serde::Serialize>(&self, value: &T) -> Result<(), PlatformError> {
        self.write_message(&frame::encode_json(value)?)
    }

    /// Reads one message and decodes its frame. `Ok(None)` on timeout.
    pub fn receive_json<T: serde::de::DeserializeOwned>(
        &self,
        timeout: Option<Duration>,
    ) -> Result<Option<T>, PlatformError> {
        match self.read_message(timeout)? {
            Some(message) => frame::decode_json(&message).map(Some),
            None => Ok(None),
        }
    }
}

/// `true` when `e` means the other end closed the pipe.
pub fn is_disconnect(e: &PlatformError) -> bool {
    // ERROR_BROKEN_PIPE, ERROR_NO_DATA (232), ERROR_PIPE_NOT_CONNECTED (233).
    matches!(e.code, ERROR_BROKEN_PIPE | 232 | 233)
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, thread};

    use dm_core::helper_proto::{FromHelper, ToHelper};

    use super::*;

    fn test_name() -> String {
        format!("{PIPE_NAME_PREFIX}{}", uuid::Uuid::new_v4())
    }

    #[test]
    fn pipe_names_and_ids_are_checked() {
        assert!(is_helper_pipe_name(&test_name()));
        assert!(!is_helper_pipe_name(r"\\.\pipe\DriverManager-x"));
        assert!(!is_helper_pipe_name(
            r"\\server\pipe\DriverManager-0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10"
        ));
        assert!(is_uuid_v4("0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10"));
        // Upper case, a version other than 4, a bad variant, the wrong length.
        assert!(!is_uuid_v4("0B0E7A8E-6C2F-4C39-8D1A-3F5E2B7C9D10"));
        assert!(!is_uuid_v4("0b0e7a8e-6c2f-1c39-8d1a-3f5e2b7c9d10"));
        assert!(!is_uuid_v4("0b0e7a8e-6c2f-4c39-cd1a-3f5e2b7c9d10"));
        assert!(!is_uuid_v4("0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d1"));
    }

    /// Live, harmless: a pipe whose DACL lets this user connect carries framed messages
    /// both ways, a large message arrives whole, and the PIDs match on both ends.
    #[test]
    fn messages_cross_a_pipe_whole() {
        let name = test_name();
        // Owner (this user) gets the same rights a production client asks for.
        let server = Arc::new(
            MessagePipe::create_server(&name, "D:P(A;;0x00100183;;;OW)(A;;0x00100183;;;BA)")
                .expect("server"),
        );
        let waiter = {
            let server = Arc::clone(&server);
            thread::spawn(move || {
                server.wait_for_client(Instant::now() + Duration::from_secs(10), &mut || Ok(()))
            })
        };
        let client = MessagePipe::connect_client(&name).expect("client");
        waiter.join().expect("thread").expect("connected");
        let me = std::process::id();
        assert_eq!(server.client_process_id().expect("client pid"), me);
        assert_eq!(client.server_process_id().expect("server pid"), me);

        // Nothing sent yet: a read times out.
        assert_eq!(
            client
                .read_message(Some(Duration::from_millis(50)))
                .expect("read"),
            None
        );

        server
            .send_json(&ToHelper::Hello {
                protocol: 1,
                nonce: "ab".repeat(16),
            })
            .expect("send");
        let hello: ToHelper = client
            .receive_json(Some(Duration::from_secs(5)))
            .expect("receive")
            .expect("message");
        assert!(matches!(hello, ToHelper::Hello { protocol: 1, .. }));

        // A message far larger than the pipe buffer, written while the other end reads.
        let big = FromHelper::Hello {
            protocol: 7,
            pid: 42,
        };
        let mut padded = serde_json::to_vec(&big).expect("json");
        padded.extend(std::iter::repeat_n(b' ', 1 << 20));
        let frame = frame::encode(&padded).expect("frame");
        let writer = {
            let frame = frame.clone();
            let client = Arc::new(client);
            let c = Arc::clone(&client);
            (thread::spawn(move || c.write_message(&frame)), client)
        };
        let got = server
            .read_message(Some(Duration::from_secs(10)))
            .expect("read")
            .expect("message");
        writer.0.join().expect("thread").expect("written");
        assert_eq!(got.len(), frame.len());
        let back: FromHelper = frame::decode_json(&got).expect("decode");
        assert_eq!(back, big);

        // The client closes: the server's next read reports a disconnect.
        drop(writer.1);
        let err = server
            .read_message(Some(Duration::from_secs(5)))
            .unwrap_err();
        assert!(is_disconnect(&err), "{err}");
    }

    /// Live, harmless: with the production DACL, a process that is not elevated cannot
    /// open the client end (ARCHITECTURE.md 4.2: only elevated processes can connect). In an
    /// elevated test run the open succeeds instead; the test then only checks that.
    #[test]
    fn the_production_dacl_refuses_unelevated_clients() {
        let name = test_name();
        let _server = MessagePipe::create_server(&name, PIPE_SDDL).expect("server");
        match MessagePipe::connect_client(&name) {
            Err(e) => assert_eq!(e.code, 5, "{e}"),
            Ok(_) => assert!(crate::token::current_process_is_elevated()),
        }
        // A second server instance of the same name is refused (first-instance flag).
        assert!(MessagePipe::create_server(&name, PIPE_SDDL).is_err());
    }
}
