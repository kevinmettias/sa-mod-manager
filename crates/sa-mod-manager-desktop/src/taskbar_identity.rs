//! The window's place on the taskbar.
//!
//! Windows groups a window's taskbar button with the pinned shortcut that
//! carries the same application id. Without one, the window is grouped by its
//! program, `sa-mod-manager.exe`: it stands apart from a pinned shortcut that
//! opens it, and pinning its own button pins that program with no command,
//! which opens no window.

/// The application id of the manager's window. A shortcut that opens the
/// window carries the same id as its `System.AppUserModel.ID`, so the open
/// window shows on that shortcut's pinned button, and pinning the window pins
/// the shortcut.
pub const TASKBAR_ID: &str = "SaModManager.Window";

/// Claim [`TASKBAR_ID`] for this process. It has to come before the first
/// window is made.
pub(crate) fn claim()
{
    #[cfg(windows)]
    {
        let id: Vec<u16> = TASKBAR_ID.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `id` is a NUL-terminated wide string that lives past the
        // call, and Windows copies it.
        let result = unsafe { set_current_process_explicit_app_user_model_id(id.as_ptr()) };
        if result < 0
        {
            crate::prelude::log_warn!("the window could not claim its taskbar id: HRESULT {result:#010x}");
        }
    }
}

#[cfg(windows)]
#[link(name = "shell32")]
unsafe extern "system" {
    #[link_name = "SetCurrentProcessExplicitAppUserModelID"]
    fn set_current_process_explicit_app_user_model_id(id: *const u16) -> i32;
}

#[cfg(all(test, windows))]
mod tests
{
    use super::*;

    #[link(name = "shell32")]
    unsafe extern "system" {
        #[link_name = "GetCurrentProcessExplicitAppUserModelID"]
        fn current_process_explicit_app_user_model_id(id: *mut *mut u16) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        #[link_name = "CoTaskMemFree"]
        fn co_task_mem_free(memory: *mut std::os::raw::c_void);
    }

    #[test]
    fn the_window_claims_the_id_its_shortcut_carries()
    {
        // Windows takes an id of at most 128 characters, without spaces.
        assert!(TASKBAR_ID.len() <= 128 && !TASKBAR_ID.contains(' '));
        claim();
        let mut id: *mut u16 = std::ptr::null_mut();
        // SAFETY: Windows writes a string it allocated into `id`, read and freed below.
        let result = unsafe { current_process_explicit_app_user_model_id(&mut id) };
        assert!(result >= 0 && !id.is_null(), "HRESULT {result:#010x}");
        // SAFETY: `id` is a NUL-terminated wide string from Windows.
        let claimed = unsafe {
            let length = (0..).take_while(|&index| return *id.add(index) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(id, length))
        };
        // SAFETY: Windows allocated `id` with CoTaskMemAlloc.
        unsafe { co_task_mem_free(id.cast()) };
        assert_eq!(claimed, TASKBAR_ID);
    }
}
