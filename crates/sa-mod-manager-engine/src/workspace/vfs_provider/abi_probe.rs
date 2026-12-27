//! Loads the provider just long enough to read its ABI version and capability bits.

use super::Path;

pub(super) struct AbiVersion
{
    pub(super) version: Option<u32>,
    pub(super) capabilities: Option<u32>,
    pub(super) error: Option<String>,
}

pub(super) const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;

#[cfg(windows)]
pub(super) fn load_abi_version(path: &Path) -> AbiVersion
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn LoadLibraryExW(
            name: *const u16,
            file: *mut c_void,
            flags: u32,
        ) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    // Resolve the provider's own dependencies (usvfs_x64.dll) from the
    // provider directory rather than the application/current directory.

    // SAFETY: every pointer passed to the loader and the exports comes from this function's own wide vector or from the provider's export table; the module stays loaded until FreeLibrary at the end, and each export's signature is pinned by include/samm_vfs_usvfs.h.
    return unsafe
    {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let export = b"samm_vfs_abi_version\0";
        let capabilities_export = b"samm_vfs_capabilities\0";
        let module = LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_WITH_ALTERED_SEARCH_PATH,
        );
        if module.is_null()
        {
            return AbiVersion {
                version: None,
                capabilities: None,
                error: Some(format!(
                    "the provider could not be loaded: {}",
                    std::io::Error::last_os_error()
                )),
            };
        }
        let procedure = GetProcAddress(module, export.as_ptr());
        if procedure.is_null()
        {
            FreeLibrary(module);
            return AbiVersion {
                version: None,
                capabilities: None,
                error: Some("the provider does not export samm_vfs_abi_version".to_string()),
            };
        }
        let abi_version: unsafe extern "system" fn() -> u32 =
            std::mem::transmute(procedure);
        let version = abi_version();
        let capabilities_procedure = GetProcAddress(module, capabilities_export.as_ptr());
        let capabilities = if capabilities_procedure.is_null()
        {
            0
        }
        else
        {
            let capabilities: unsafe extern "system" fn() -> u32 =
                std::mem::transmute(capabilities_procedure);
            capabilities()
        };
        FreeLibrary(module);
        AbiVersion {
            version: Some(version),
            capabilities: Some(capabilities),
            error: None,
        }
    };
}
