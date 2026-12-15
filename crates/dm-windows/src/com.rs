//! COM apartment setup for the threads that use COM (WMI, Windows Update Agent).

use std::marker::PhantomData;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// Joins this thread to the multithreaded apartment and leaves it on drop. Create it first
/// on a thread and drop it last, after every COM object of the thread was released.
pub(crate) struct ComApartment {
    /// Neither Send nor Sync: the value stays on the thread that initialised COM.
    _thread_bound: PhantomData<*const ()>,
}

impl ComApartment {
    pub(crate) fn multithreaded() -> windows::core::Result<Self> {
        // SAFETY: no reserved pointer; the matching CoUninitialize runs in Drop on the same
        // thread, because the value cannot leave it.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self {
            _thread_bound: PhantomData,
        })
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        // SAFETY: created only after `CoInitializeEx` succeeded on this same thread (the
        // value cannot leave it), and dropped on it after every COM object of the apartment
        // was released.
        unsafe { CoUninitialize() };
    }
}
