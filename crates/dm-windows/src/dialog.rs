//! The helper's own confirmation dialog (D21, ARCHITECTURE.md 12.1 step 6): after the
//! helper has verified everything on its staged copy, it shows what it is about to change
//! in a task dialog of its own, in the elevated process, so that a compromised app cannot
//! change what the user agrees to. Cancel is the default button; closing the dialog or
//! pressing Escape counts as Cancel.
//!
//! `TaskDialogIndirect` is in version 6 of `comctl32.dll`, which only the helper's manifest
//! selects; it is loaded by base name so that the activation context applies (`syslib`).
//! The dialog runs on its own thread, which owns the dialog's message loop.

use dm_core::error::PlatformError;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::Controls::{
            TASKDIALOG_BUTTON, TASKDIALOG_COMMON_BUTTON_FLAGS, TASKDIALOG_FLAGS, TASKDIALOGCONFIG,
            TASKDIALOGCONFIG_0, TD_WARNING_ICON, TDCBF_CANCEL_BUTTON,
            TDF_ALLOW_DIALOG_CANCELLATION, TDF_EXPANDED_BY_DEFAULT, TDF_SIZE_TO_CONTENT,
        },
    },
    core::{BOOL, HRESULT, PCWSTR},
};

use crate::{syslib::SystemLibrary, wide::to_wide};

/// The button ID of the confirm button (custom IDs start above the common ones).
const CONFIRM_ID: i32 = 100;
/// `IDCANCEL`.
const IDCANCEL: i32 = 2;

type TaskDialogIndirectFn =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

/// The texts of the confirmation dialog, already final (built by the helper).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmDialog {
    pub title: String,
    pub instruction: String,
    pub content: String,
    /// Every device, driver and risk. Shown expanded from the start
    /// (`TDF_EXPANDED_BY_DEFAULT`); the user may collapse it.
    pub details: String,
    pub confirm_label: String,
}

/// The dialog's flags: Escape and the close box cancel; the window fits its text; the
/// details (what will change) are shown expanded, so the user sees them before choosing.
fn dialog_flags() -> TASKDIALOG_FLAGS {
    TASKDIALOG_FLAGS(
        TDF_ALLOW_DIALOG_CANCELLATION.0 | TDF_SIZE_TO_CONTENT.0 | TDF_EXPANDED_BY_DEFAULT.0,
    )
}

/// Shows the dialog and waits. `Ok(true)` only when the user pressed the confirm button.
pub fn confirm(dialog: &ConfirmDialog) -> Result<bool, PlatformError> {
    let dialog = dialog.clone();
    std::thread::Builder::new()
        .name("dm-confirm".into())
        .spawn(move || show(&dialog))
        .map_err(|e| crate::acl::io_error("CreateThread", &e))?
        .join()
        .unwrap_or_else(|_| {
            Err(PlatformError {
                api: "TaskDialogIndirect",
                code: 1,
                message: "the dialog thread panicked".into(),
            })
        })
}

fn show(dialog: &ConfirmDialog) -> Result<bool, PlatformError> {
    let library = SystemLibrary::load_side_by_side("comctl32.dll")?;
    let raw = library.symbol("TaskDialogIndirect\0")?;
    // SAFETY: `raw` is comctl32's `TaskDialogIndirect` export, whose SDK signature is the
    // one declared; both are `extern "system"` function pointers.
    let task_dialog: TaskDialogIndirectFn = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, TaskDialogIndirectFn>(raw)
    };

    let title = to_wide(&dialog.title);
    let instruction = to_wide(&dialog.instruction);
    let content = to_wide(&dialog.content);
    let details = to_wide(&dialog.details);
    let label = to_wide(&dialog.confirm_label);
    let buttons = [TASKDIALOG_BUTTON {
        nButtonID: CONFIRM_ID,
        pszButtonText: PCWSTR(label.as_ptr()),
    }];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: HWND::default(),
        dwFlags: dialog_flags(),
        dwCommonButtons: TASKDIALOG_COMMON_BUTTON_FLAGS(TDCBF_CANCEL_BUTTON.0),
        pszWindowTitle: PCWSTR(title.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_WARNING_ICON,
        },
        pszMainInstruction: PCWSTR(instruction.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDCANCEL,
        pszExpandedInformation: if dialog.details.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(details.as_ptr())
        },
        ..Default::default()
    };
    let mut pressed = 0i32;
    // SAFETY: `config` names its size and points only to buffers of this function that
    // outlive the call; no radio buttons or verification check box are requested.
    let hr = unsafe {
        task_dialog(
            &config,
            &mut pressed,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    hr.ok()
        .map_err(|e| crate::drvlist::platform_error("TaskDialogIndirect", &e))?;
    Ok(pressed == CONFIRM_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a process without the version 6 manifest, comctl32 v5 has no
    /// `TaskDialogIndirect`: the dialog fails instead of showing, which the helper treats
    /// as Cancel. (The real dialog is shown only by the helper, in a VM.)
    #[test]
    fn without_the_manifest_the_dialog_is_unavailable() {
        let library = SystemLibrary::load_side_by_side("comctl32.dll").expect("comctl32");
        assert!(library.symbol("TaskDialogIndirect\0").is_err());
    }

    #[test]
    fn the_details_start_expanded_and_escape_cancels() {
        let flags = dialog_flags().0;
        assert_ne!(flags & TDF_EXPANDED_BY_DEFAULT.0, 0);
        assert_ne!(flags & TDF_ALLOW_DIALOG_CANCELLATION.0, 0);
    }
}
