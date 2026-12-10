//! CfgMgr32 calls: the device ID list, device nodes and their properties
//! (ARCHITECTURE.md 8.1). Unprivileged.

use dm_core::error::PlatformError;
use windows::{
    Win32::Devices::{
        DeviceAndDriverInstallation::{
            CM_GETIDLIST_FILTER_NONE, CM_GETIDLIST_FILTER_PRESENT, CM_Get_DevNode_PropertyW,
            CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW, CM_LOCATE_DEVNODE_NORMAL,
            CM_LOCATE_DEVNODE_PHANTOM, CM_Locate_DevNodeW, CONFIGRET, CR_BUFFER_SMALL,
            CR_INVALID_DEVNODE, CR_NO_SUCH_DEVNODE, CR_NO_SUCH_VALUE, CR_SUCCESS,
        },
        Properties::DEVPROPTYPE,
    },
    core::PCWSTR,
};

use crate::{
    devprop::RawProperty,
    wide::{split_multi_sz, to_wide},
};

/// A key the property reader accepts (`DEVPKEY_*`).
pub(crate) use windows::Win32::Foundation::DEVPROPKEY;

/// How often a two-call sizing loop retries when the value grew between the calls.
const SIZE_RETRIES: usize = 8;

/// A failed CfgMgr32 call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CmError {
    pub api: &'static str,
    pub cr: u32,
}

impl CmError {
    /// The device node left while the scan read it. A handle whose node was removed reads
    /// as `CR_NO_SUCH_DEVNODE` or as `CR_INVALID_DEVNODE`.
    pub(crate) fn device_gone(self) -> bool {
        self.cr == CR_NO_SUCH_DEVNODE.0 || self.cr == CR_INVALID_DEVNODE.0
    }
}

impl From<CmError> for PlatformError {
    fn from(e: CmError) -> Self {
        PlatformError {
            api: e.api,
            code: e.cr,
            message: format!("CONFIGRET {}", e.cr),
        }
    }
}

fn check(api: &'static str, cr: CONFIGRET) -> Result<(), CmError> {
    if cr == CR_SUCCESS {
        Ok(())
    } else {
        Err(CmError { api, cr: cr.0 })
    }
}

/// Device instance IDs, present devices only unless `include_not_present`.
pub(crate) fn device_ids(include_not_present: bool) -> Result<Vec<String>, CmError> {
    let filter = if include_not_present {
        CM_GETIDLIST_FILTER_NONE
    } else {
        CM_GETIDLIST_FILTER_PRESENT
    };
    let mut last = CmError {
        api: "CM_Get_Device_ID_ListW",
        cr: CR_BUFFER_SMALL.0,
    };
    for _ in 0..SIZE_RETRIES {
        let mut len = 0u32;
        // SAFETY: `len` is a valid out pointer for the call; a null filter is allowed
        // with these flags and means "no enumerator filter".
        let cr = unsafe { CM_Get_Device_ID_List_SizeW(&mut len, PCWSTR::null(), filter) };
        check("CM_Get_Device_ID_List_SizeW", cr)?;
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` is a writable buffer of `len` UTF-16 units; the slice carries its
        // length to the API.
        let cr = unsafe { CM_Get_Device_ID_ListW(PCWSTR::null(), &mut buf, filter) };
        if cr == CR_BUFFER_SMALL {
            // A device arrived between the two calls.
            last.cr = cr.0;
            continue;
        }
        check("CM_Get_Device_ID_ListW", cr)?;
        return Ok(split_multi_sz(&buf));
    }
    Err(last)
}

/// The device node of `instance_id`. `Ok(None)` when no such node exists (it left
/// during the scan, or a phantom was asked for without `phantom`).
pub(crate) fn locate(instance_id: &str, phantom: bool) -> Result<Option<u32>, CmError> {
    let flags = if phantom {
        CM_LOCATE_DEVNODE_PHANTOM
    } else {
        CM_LOCATE_DEVNODE_NORMAL
    };
    let id = to_wide(instance_id);
    let mut devinst = 0u32;
    // SAFETY: `id` is NUL-terminated and outlives the call; `devinst` is a valid out
    // pointer.
    let cr = unsafe { CM_Locate_DevNodeW(&mut devinst, PCWSTR(id.as_ptr()), flags) };
    if cr == CR_NO_SUCH_DEVNODE {
        return Ok(None);
    }
    check("CM_Locate_DevNodeW", cr)?;
    Ok(Some(devinst))
}

/// One property of a device node. `Ok(None)` when the node has no value for `key`.
pub(crate) fn property(devinst: u32, key: &DEVPROPKEY) -> Result<Option<RawProperty>, CmError> {
    let mut data: Vec<u8> = Vec::new();
    for _ in 0..SIZE_RETRIES {
        let mut ty = DEVPROPTYPE(0);
        let mut size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let buffer = if data.is_empty() {
            None
        } else {
            Some(data.as_mut_ptr())
        };
        // SAFETY: `key` points to a valid DEVPROPKEY; `ty` and `size` are valid out
        // pointers; `buffer` is either absent (size query, with `size` 0) or points to
        // `data`, which holds exactly `size` writable bytes.
        let cr = unsafe { CM_Get_DevNode_PropertyW(devinst, key, &mut ty, buffer, &mut size, 0) };
        if cr == CR_NO_SUCH_VALUE {
            return Ok(None);
        }
        if cr == CR_BUFFER_SMALL {
            data = vec![0u8; size as usize];
            continue;
        }
        check("CM_Get_DevNode_PropertyW", cr)?;
        data.truncate(size as usize);
        return Ok(Some(RawProperty { ty: ty.0, data }));
    }
    Err(CmError {
        api: "CM_Get_DevNode_PropertyW",
        cr: CR_BUFFER_SMALL.0,
    })
}
