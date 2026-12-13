
#[cfg(windows)]
pub(crate) mod api
{
    use super::{
        ERROR_BUFFER_CHARS, VFS_ABI_VERSION, hash_gate, provider_path, vfs_provider_status,
    };
    use crate::prelude::{AppError, sha256_file};
    use std::ffi::{OsStr, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    type AbiFn = unsafe extern "system" fn() -> u32;
    type CapabilitiesFn = unsafe extern "system" fn() -> u32;
    type CreateFn = unsafe extern "system" fn(
        *const u16,
        *const u16,
        *mut u16,
        usize,
    ) -> *mut c_void;
    type MountFn = unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        *const u16,
        u32,
    ) -> i32;
    type LaunchFn = unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        *const u16,
        *const u16,
        *mut u16,
        usize,
    ) -> i64;
    type DestroyFn = unsafe extern "system" fn(*mut c_void);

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

    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;
    const EXPORT_ABI: &[u8] = b"samm_vfs_abi_version\0";
    const EXPORT_CAPABILITIES: &[u8] = b"samm_vfs_capabilities\0";
    const EXPORT_CREATE: &[u8] = b"samm_vfs_create\0";
    const EXPORT_MOUNT: &[u8] = b"samm_vfs_mount\0";
    const EXPORT_LAUNCH: &[u8] = b"samm_vfs_launch\0";
    const EXPORT_DESTROY: &[u8] = b"samm_vfs_destroy\0";

    struct VfsApiFns
    {
        create: CreateFn,
        mount: MountFn,
        launch: LaunchFn,
        destroy: DestroyFn,
    }

    pub(crate) struct VfsProviderApi
    {
        module: *mut c_void,
        pub(crate) path: String,
        pub(crate) capabilities: u32,
        api: VfsApiFns,
    }

    impl Drop for VfsProviderApi
    {
        fn drop(&mut self)
        {
            // SAFETY: module is the handle LoadLibraryExW returned when this value was built and is released only here, once, in Drop.
            unsafe
            {
                FreeLibrary(self.module);
            }
        }
    }

    fn decode_error(buffer: &[u16]) -> String
    {
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        return String::from_utf16_lossy(&buffer[..end]);
    }

    pub(crate) fn open() -> Result<VfsProviderApi, AppError>
    {
        let status = vfs_provider_status();
        if !status.available
        {
            return Err(AppError::Usage(
                status
                    .reason
                    .unwrap_or_else(|| "the VFS provider is not available".to_string()),
            ));
        }
        let Some(path) = provider_path() else {
            return Err(AppError::Usage(
                "no VFS provider path could be resolved".to_string(),
            ));
        };
        // Re-check the pin at load time; vfs_provider_status hashed it a
        // moment ago, but the file could have changed since.
        let sha256 = sha256_file(&path).ok();
        if let Err(reason) =
            hash_gate(crate::settings::vfs_provider_sha256(), sha256.as_deref())
        {
            return Err(AppError::Usage(reason));
        }
        // SAFETY: the wide path is NUL-terminated and lives for the call; the returned handle is checked for null before any use.
        let module = unsafe {
            let wide_path = wide_string(path.as_os_str());
            LoadLibraryExW(
                wide_path.as_ptr(),
                std::ptr::null_mut(),
                LOAD_WITH_ALTERED_SEARCH_PATH,
            )
        };
        if module.is_null()
        {
            return Err(AppError::Tool(format!(
                "the VFS provider could not be loaded: {}",
                std::io::Error::last_os_error()
            )));
        }
        let result = (|| -> Result<VfsProviderApi, AppError> {
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_abi_version; include/samm_vfs_usvfs.h pins that export to an extern "system" fn() -> u32, and the module stays loaded for the call.
            let abi_version = unsafe {
                let abi_pointer =
                    resolve_export(module, EXPORT_ABI).map_err(AppError::Usage)?;
                let abi: AbiFn = std::mem::transmute(abi_pointer);
                abi()
            };
            if abi_version != VFS_ABI_VERSION
            {
                return Err(AppError::Usage(format!(
                    "provider ABI {abi_version} does not match the expected {VFS_ABI_VERSION}"
                )));
            }
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_capabilities; the provider header pins the export to an extern "system" fn() -> u32, and the module stays loaded for the call.
            let capabilities = unsafe {
                let capabilities_pointer =
                    resolve_export(module, EXPORT_CAPABILITIES).map_err(AppError::Usage)?;
                let capabilities_fn: CapabilitiesFn = std::mem::transmute(capabilities_pointer);
                capabilities_fn()
            };
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_create; the provider header pins its signature, so the address is a CreateFn.
            let create_fn: CreateFn = unsafe {
                let create_pointer =
                    resolve_export(module, EXPORT_CREATE).map_err(AppError::Usage)?;
                std::mem::transmute(create_pointer)
            };
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_mount; the provider header pins its signature, so the address is a MountFn.
            let mount_fn: MountFn = unsafe {
                let mount_pointer =
                    resolve_export(module, EXPORT_MOUNT).map_err(AppError::Usage)?;
                std::mem::transmute(mount_pointer)
            };
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_launch; the provider header pins its signature, so the address is a LaunchFn.
            let launch_fn: LaunchFn = unsafe {
                let launch_pointer =
                    resolve_export(module, EXPORT_LAUNCH).map_err(AppError::Usage)?;
                std::mem::transmute(launch_pointer)
            };
            // SAFETY: resolve proves GetProcAddress returned samm_vfs_destroy; the provider header pins its signature, so the address is a DestroyFn.
            let destroy_fn: DestroyFn = unsafe {
                let destroy_pointer =
                    resolve_export(module, EXPORT_DESTROY).map_err(AppError::Usage)?;
                std::mem::transmute(destroy_pointer)
            };
            return Ok(VfsProviderApi {
                module,
                path: path.display().to_string(),
                capabilities,
                api: VfsApiFns {
                    create: create_fn,
                    mount: mount_fn,
                    launch: launch_fn,
                    destroy: destroy_fn,
                },
            });
        })();
        if result.is_err()
        {
            // SAFETY: module was loaded just above on a path that stores it nowhere, so this is its only owner.
            unsafe
            {
                FreeLibrary(module);
            }
        }
        return result;
    }

    fn wide_string(value: &OsStr) -> Vec<u16>
    {
        return value
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
    }

    fn resolve_export(module: *mut c_void, name: &[u8]) -> Result<*const c_void, String>
    {
        // SAFETY: module is a live module handle owned by VfsProviderApi; name is a NUL-terminated export string from a static constant.
        let procedure = unsafe { GetProcAddress(module, name.as_ptr()) };
        if procedure.is_null()
        {
            let text = name
                .iter()
                .take_while(|byte| **byte != 0)
                .map(|byte| *byte as char)
                .collect::<String>();
            return Err(format!("provider does not export {text}"));
        }
        return Ok(procedure);
    }

    impl VfsProviderApi
    {
        pub(crate) fn create(
            &self,
            game_root: &Path,
            log_path: Option<&Path>,
        ) -> Result<*mut c_void, AppError>
        {
            let mut error = [0u16; ERROR_BUFFER_CHARS];
            // SAFETY: the function pointer was resolved and ABI-checked at load; the wide buffers are NUL-terminated and outlive the call, and the error buffer's length is passed.
            let handle = unsafe {
                let root = wide_string(game_root.as_os_str());
                let log = log_path.map(|path| wide_string(path.as_os_str()));
                (self.api.create)(
                    root.as_ptr(),
                    log.as_ref()
                        .map(|value| value.as_ptr())
                        .unwrap_or(std::ptr::null()),
                    error.as_mut_ptr(),
                    error.len(),
                )
            };
            if handle.is_null()
            {
                return Err(AppError::Tool(format!(
                    "the VFS provider could not create a session: {}",
                    decode_error(&error)
                )));
            }
            return Ok(handle);
        }

        pub(crate) fn mount(
            &self,
            handle: *mut c_void,
            source: &Path,
            target: &str,
            flags: u32,
        ) -> Result<(), AppError>
        {
            // SAFETY: handle is a non-null session handle returned by create and owned by the caller; the wide buffers are NUL-terminated and outlive the call.
            let result = unsafe {
                let source = wide_string(source.as_os_str());
                let target = wide_string(OsStr::new(target));
                (self.api.mount)(
                    handle,
                    source.as_ptr(),
                    target.as_ptr(),
                    flags,
                )
            };
            if result != 0
            {
                return Err(AppError::Tool(format!(
                    "the VFS provider could not mount a directory ({result})"
                )));
            }
            return Ok(());
        }

        pub(crate) fn launch_from_arguments(
            &self,
            handle: *mut c_void,
            exe: &Path,
            arguments: Option<&str>,
            working_dir: &Path,
        ) -> Result<u32, AppError>
        {
            let mut error = [0u16; ERROR_BUFFER_CHARS];
            // SAFETY: handle is a non-null session handle returned by create; the wide buffers and the error buffer outlive the call and their lengths are passed.
            let result = unsafe {
                let exe_wide = wide_string(exe.as_os_str());
                let arguments_wide = arguments.map(|value| wide_string(OsStr::new(value)));
                let working_wide = wide_string(working_dir.as_os_str());
                (self.api.launch)(
                    handle,
                    exe_wide.as_ptr(),
                    arguments_wide
                        .as_ref()
                        .map(|value| value.as_ptr())
                        .unwrap_or(std::ptr::null()),
                    working_wide.as_ptr(),
                    error.as_mut_ptr(),
                    error.len(),
                )
            };
            if result <= 0
            {
                return Err(AppError::Tool(format!(
                    "the VFS provider could not launch the game ({result}): {}",
                    decode_error(&error)
                )));
            }
            return Ok(result as u32);
        }

        pub(crate) fn destroy(&self, handle: *mut c_void)
        {
            if !handle.is_null()
            {
                // SAFETY: handle was checked non-null and came from create; destroy is its final use.
                unsafe
                {
                    (self.api.destroy)(handle);
                }
            }
        }
    }
}


#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_environment_path_wins_and_the_config_directory_is_the_fallback()
    {
        let config = Path::new("C:/Users/example/AppData/Roaming/sa-mod-manager");
        assert_eq!(
            resolve_provider_path(Some("D:/providers/custom.dll"), Some(config)),
            Some(PathBuf::from("D:/providers/custom.dll"))
        );
        assert_eq!(
            resolve_provider_path(Some("  "), Some(config)),
            Some(config.join("providers").join(VFS_PROVIDER_DLL))
        );
        assert_eq!(resolve_provider_path(None, None), None);
    }

    #[test]
    fn a_pinned_hash_must_match_before_loading()
    {
        assert!(hash_gate(None, Some("sha256:aa")).is_ok());
        assert!(hash_gate(Some("sha256:aa"), Some("sha256:aa")).is_ok());
        assert!(hash_gate(Some("sha256:aa"), Some("sha256:bb")).is_err());
        assert!(hash_gate(Some("sha256:aa"), None).is_err());
    }

    #[test]
    fn a_missing_provider_is_reported_not_panicked()
    {
        let status = vfs_provider_status();
        assert_eq!(status.expected_abi, VFS_ABI_VERSION);
        if !status.available
        {
            assert!(status.reason.is_some());
        }
    }
}
