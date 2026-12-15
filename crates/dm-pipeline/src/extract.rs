//! CAB extraction into the job's work folder (ARCHITECTURE.md 11.2 step 5, 11.3).
//!
//! Cabinets are read with the `cab` crate (MSZIP and LZX); Quantum folders are refused.
//! Every file name in the cabinet must pass [`validate_relative_path`] before anything is
//! written: `/` and `\` count alike, and absolute, drive, UNC and device paths, `..` and
//! `.` segments, empty segments, `:` (alternate data streams), the characters Windows
//! refuses in names, control characters, trailing dots or spaces and reserved DOS names are
//! all rejected. Names without the cabinet's UTF-8 flag must be ASCII (the `cab` crate
//! cannot decode the OEM code page), and a name that does not decode cleanly is refused.
//!
//! Each file is created new (`create_new`, never overwritten), and its folder's canonical
//! path must stay under the canonical extraction root. The file count, each file's size and
//! the total size are capped (10 000 files, 2 GiB, 8 GiB) both by the sizes the cabinet
//! declares and by the bytes actually written. The executable attribute is ignored and
//! nothing extracted is ever run. Nested archives are not opened.
//!
//! Every refusal is `ErrorCode::PackageInvalid`, a security block. Blocking; jobs call it
//! through `tokio::task::spawn_blocking`.

use dm_core::ts;
use std::{
    collections::HashSet,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use cab::{Cabinet, CompressionType};
use dm_core::error::{AppError, ErrorCode};

/// Caps of ARCHITECTURE.md 11.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractLimits {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_files: 10_000,
            max_file_bytes: 2 << 30,
            max_total_bytes: 8 << 30,
        }
    }
}

/// One extracted file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedFile {
    /// Relative to the extraction root, `/`-separated, as validated.
    pub path: String,
    pub size: u64,
}

fn invalid(detail: impl Into<String>) -> AppError {
    AppError::new(
        ErrorCode::PackageInvalid,
        ts!(tr: "Paket güvenli biçimde açılamadı, bu yüzden engellendi.", en: "The package could not be opened safely, so it was blocked."),
    )
    .with_detail(detail)
}

/// Names Windows reserves for devices, compared without extension and trailing spaces.
fn is_reserved_dos_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or_default().trim_end();
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return true;
    }
    let numbered = |prefix: &str| {
        upper.strip_prefix(prefix).is_some_and(|rest| {
            let mut chars = rest.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        })
    };
    numbered("COM") || numbered("LPT")
}

/// Checks one relative path from an untrusted source (a cabinet entry, or a
/// `FileDigest::path` this app builds) and returns its segments. `/` and `\` separate
/// segments alike. Refused: an empty path; a leading separator (absolute, UNC, device
/// paths such as `\\?\` and `\\.\`); a drive or any other `:`; empty, `.` and `..`
/// segments; `< > " | ? *`; control characters; a segment ending in a dot or a space; a
/// reserved DOS name.
pub fn validate_relative_path(path: &str) -> Result<Vec<&str>, String> {
    if path.is_empty() {
        return Err("empty name".into());
    }
    if path.starts_with(['/', '\\']) {
        return Err(format!("{path:?} is absolute"));
    }
    if path.contains(':') {
        return Err(format!("{path:?} contains a colon"));
    }
    if path.chars().any(|c| c.is_control()) {
        return Err(format!("{path:?} contains a control character"));
    }
    if path.contains(['<', '>', '"', '|', '?', '*']) {
        return Err(format!("{path:?} contains a character Windows refuses"));
    }
    let segments: Vec<&str> = path.split(['/', '\\']).collect();
    for segment in &segments {
        match *segment {
            "" => return Err(format!("{path:?} has an empty segment")),
            "." | ".." => return Err(format!("{path:?} has a relative segment")),
            s if s.ends_with(['.', ' ']) => {
                return Err(format!("{path:?} has a segment ending in a dot or space"));
            }
            s if is_reserved_dos_name(s) => {
                return Err(format!("{path:?} uses a reserved device name"));
            }
            _ => {}
        }
    }
    Ok(segments)
}

/// The name of a cabinet entry, if it decodes exactly (11.3 "honour the UTF-8 name flag").
fn decoded_name(name: &str, utf8_flag: bool) -> Result<&str, String> {
    if name.contains('\u{fffd}') {
        return Err(format!("{name:?} is not valid UTF-8"));
    }
    if !utf8_flag && !name.is_ascii() {
        return Err(format!(
            "{name:?} is not ASCII and the cabinet does not mark it as UTF-8"
        ));
    }
    Ok(name)
}

struct Entry {
    name: String,
    segments: Vec<String>,
    size: u64,
}

/// Lists and checks every entry before anything is written.
fn plan_entries<R: Read + io::Seek>(
    cabinet: &Cabinet<R>,
    limits: &ExtractLimits,
) -> Result<Vec<Entry>, AppError> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut total: u64 = 0;
    for folder in cabinet.folder_entries() {
        if let CompressionType::Quantum(..) = folder.compression_type() {
            return Err(invalid("the cabinet uses Quantum compression"));
        }
        for file in folder.file_entries() {
            let name = decoded_name(file.name(), file.is_name_utf()).map_err(invalid)?;
            let segments = validate_relative_path(name).map_err(invalid)?;
            // Windows names compare case-insensitively: two entries must not land on
            // one file.
            let key = segments.join("\\").to_lowercase();
            if !seen.insert(key) {
                return Err(invalid(format!("{name:?} appears twice")));
            }
            let size = u64::from(file.uncompressed_size());
            if size > limits.max_file_bytes {
                return Err(invalid(format!("{name:?} is larger than allowed")));
            }
            total = total.saturating_add(size);
            if total > limits.max_total_bytes {
                return Err(invalid("the cabinet is larger than allowed"));
            }
            if entries.len() == limits.max_files {
                return Err(invalid("the cabinet has more files than allowed"));
            }
            entries.push(Entry {
                name: name.to_owned(),
                segments: segments.into_iter().map(str::to_owned).collect(),
                size,
            });
        }
    }
    Ok(entries)
}

/// Extracts `cab` into `dest`, which must not exist yet; it is created, empty, and only
/// this call writes into it. Returns the files written, in cabinet order. On an error,
/// files already written stay for the caller's cleanup of the job folder.
pub fn extract_cab(
    cab: &Path,
    dest: &Path,
    limits: &ExtractLimits,
) -> Result<Vec<ExtractedFile>, AppError> {
    let io_err = |what: &str, e: io::Error| invalid(format!("{what}: {e}"));
    let file = fs::File::open(cab).map_err(|e| io_err("open the cabinet", e))?;
    let mut cabinet =
        Cabinet::new(io::BufReader::new(file)).map_err(|e| io_err("read the cabinet", e))?;
    let entries = plan_entries(&cabinet, limits)?;

    fs::create_dir(dest).map_err(|e| io_err("create the extraction folder", e))?;
    let root = fs::canonicalize(dest).map_err(|e| io_err("resolve the extraction folder", e))?;
    let mut written_total: u64 = 0;
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        let mut target: PathBuf = root.clone();
        for segment in &entry.segments {
            target.push(segment);
        }
        let parent = target
            .parent()
            .ok_or_else(|| invalid(format!("{:?} has no folder", entry.name)))?;
        fs::create_dir_all(parent).map_err(|e| io_err("create a folder", e))?;
        let real_parent = fs::canonicalize(parent).map_err(|e| io_err("resolve a folder", e))?;
        if !real_parent.starts_with(&root) {
            return Err(invalid(format!(
                "{:?} would land outside the extraction folder",
                entry.name
            )));
        }
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| io_err(&format!("create {:?}", entry.name), e))?;
        let reader = cabinet
            .read_file(&entry.name)
            .map_err(|e| io_err(&format!("read {:?}", entry.name), e))?;
        // One byte more than declared shows a cabinet that lies about a size.
        let mut limited = reader.take(entry.size.saturating_add(1));
        let written = io::copy(&mut limited, &mut output)
            .map_err(|e| io_err(&format!("unpack {:?}", entry.name), e))?;
        if written != entry.size {
            return Err(invalid(format!(
                "{:?} has {written} bytes, the cabinet declares {}",
                entry.name, entry.size
            )));
        }
        written_total = written_total.saturating_add(written);
        if written_total > limits.max_total_bytes {
            return Err(invalid("the cabinet is larger than allowed"));
        }
        output
            .sync_all()
            .map_err(|e| io_err(&format!("write {:?}", entry.name), e))?;
        out.push(ExtractedFile {
            path: entry.segments.join("/"),
            size: written,
        });
    }
    tracing::info!(
        files = out.len(),
        bytes = written_total,
        "package extracted"
    );
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Cursor, Write};

    use cab::{CabinetBuilder, CompressionType};

    use super::*;
    use crate::persist::tests::temp_dir;

    /// A cabinet with these files, MSZIP-compressed.
    pub(crate) fn cabinet(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = CabinetBuilder::new();
        {
            let folder = builder.add_folder(CompressionType::MsZip);
            for (name, _) in files {
                folder.add_file(*name);
            }
        }
        let mut writer = builder.build(Cursor::new(Vec::new())).unwrap();
        let mut index = 0;
        while let Some(mut file) = writer.next_file().unwrap() {
            file.write_all(files[index].1).unwrap();
            index += 1;
        }
        writer.finish().unwrap().into_inner()
    }

    fn write_cab(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join("package.cab");
        fs::write(&path, cabinet(files)).unwrap();
        path
    }

    #[test]
    fn extracts_files_and_folders_with_either_separator() {
        let dir = temp_dir("extract-ok");
        let cab = write_cab(
            &dir,
            &[
                ("driver.inf", b"[Version]"),
                ("amd64\\driver.sys", b"MZ\x90\x00"),
                ("amd64/sub/readme.txt", b"hello"),
            ],
        );
        let dest = dir.join("x");
        let files = extract_cab(&cab, &dest, &ExtractLimits::default()).unwrap();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            ["driver.inf", "amd64/driver.sys", "amd64/sub/readme.txt"]
        );
        assert_eq!(files[1].size, 4);
        assert_eq!(
            fs::read(dest.join("amd64").join("sub").join("readme.txt")).unwrap(),
            b"hello"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsafe_names_are_refused_before_anything_is_written() {
        for name in [
            "..\\evil.inf",
            "a/../../evil.inf",
            "\\abs.inf",
            "/abs.inf",
            "\\\\server\\share\\x.inf",
            "\\\\?\\C:\\x.inf",
            "C:\\x.inf",
            "c:x.inf",
            "file.inf:stream",
            "a//b.inf",
            "./a.inf",
            "trailing.",
            "trailing ",
            "CON",
            "nul.txt",
            "com1.sys",
            "LPT9",
            "dir/aux.inf",
            "bad\u{1}.inf",
            "what?.inf",
        ] {
            let dir = temp_dir("extract-bad");
            let cab = write_cab(&dir, &[("ok.inf", b"x"), (name, b"evil")]);
            let dest = dir.join("x");
            let err = extract_cab(&cab, &dest, &ExtractLimits::default()).unwrap_err();
            assert_eq!(err.code, ErrorCode::PackageInvalid, "{name:?}");
            assert!(err.code.is_security_block());
            // Checked before writing: not even the good file exists.
            assert!(!dest.exists(), "{name:?}");
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn plain_names_pass_validation() {
        for name in [
            "driver.inf",
            "x64/driver.sys",
            "Console.dll",
            "com10.sys",
            "lpt.inf",
            "a.b.c",
        ] {
            assert!(validate_relative_path(name).is_ok(), "{name:?}");
        }
        assert_eq!(
            validate_relative_path("a\\b/c").unwrap(),
            vec!["a", "b", "c"]
        );
        assert!(validate_relative_path("").is_err());
    }

    #[test]
    fn duplicate_names_differing_in_case_are_refused() {
        let dir = temp_dir("extract-dup");
        let cab = write_cab(&dir, &[("Driver.inf", b"a"), ("driver.INF", b"b")]);
        let err = extract_cab(&cab, &dir.join("x"), &ExtractLimits::default()).unwrap_err();
        assert_eq!(err.code, ErrorCode::PackageInvalid);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn caps_apply_to_count_file_size_and_total() {
        let dir = temp_dir("extract-caps");
        let cab = write_cab(
            &dir,
            &[
                ("a.bin", &[0u8; 100]),
                ("b.bin", &[0u8; 100]),
                ("c.bin", &[0u8; 100]),
            ],
        );
        let caps = [
            ExtractLimits {
                max_files: 2,
                ..ExtractLimits::default()
            },
            ExtractLimits {
                max_file_bytes: 99,
                ..ExtractLimits::default()
            },
            ExtractLimits {
                max_total_bytes: 250,
                ..ExtractLimits::default()
            },
        ];
        for (i, limits) in caps.iter().enumerate() {
            let dest = dir.join(format!("x{i}"));
            let err = extract_cab(&cab, &dest, limits).unwrap_err();
            assert_eq!(err.code, ErrorCode::PackageInvalid, "{limits:?}");
            assert!(!dest.exists());
        }
        assert_eq!(
            extract_cab(&cab, &dir.join("ok"), &ExtractLimits::default())
                .unwrap()
                .len(),
            3
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_destination_or_a_broken_cabinet_is_refused() {
        let dir = temp_dir("extract-misc");
        let cab = write_cab(&dir, &[("a.inf", b"x")]);
        let dest = dir.join("x");
        fs::create_dir_all(&dest).unwrap();
        assert!(extract_cab(&cab, &dest, &ExtractLimits::default()).is_err());
        fs::write(dir.join("broken.cab"), b"MSCF but not really").unwrap();
        let err = extract_cab(
            &dir.join("broken.cab"),
            &dir.join("y"),
            &ExtractLimits::default(),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::PackageInvalid);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_must_decode_exactly() {
        assert!(decoded_name("plain.inf", false).is_ok());
        assert!(decoded_name("caf\u{e9}.inf", true).is_ok());
        assert!(decoded_name("caf\u{e9}.inf", false).is_err());
        assert!(decoded_name("bad\u{fffd}.inf", true).is_err());
        assert!(is_reserved_dos_name("COM\u{b9}"));
        assert!(is_reserved_dos_name("con .txt"));
        assert!(!is_reserved_dos_name("console"));
    }
}
