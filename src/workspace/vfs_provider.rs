use crate::prelude::*;

/// The optional USVFS-based provider. It is never linked or bundled: the
/// manager only reports whether a user-installed provider is loadable, and a
/// future launch path would use it through the same C ABI.
pub(crate) const VFS_PROVIDER_ENV: &str = "SA_MOD_MANAGER_VFS_PROVIDER";
pub(crate) const VFS_PROVIDER_DLL: &str = "samm-vfs-usvfs.dll";
/// Kept in sync with `include/samm_vfs_usvfs.h` in the provider repository.
pub(crate) const VFS_ABI_VERSION: u32 = 2;
const VFS_CAP_MOUNT: u32 = 1 << 0;
const VFS_CAP_LAUNCH: u32 = 1 << 1;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsProviderStatus
{
    pub(crate) available: bool,
    pub(crate) path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) abi_version: Option<u32>,
    pub(crate) expected_abi: u32,
    /// SHA-256 of the provider file, for pinning before a load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    /// The provider reports that it can mount overlays.
    pub(crate) mount_supported: bool,
    /// The provider reports that it can launch an isolated game process.
    pub(crate) launch_supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
}

/// Explicit provider path resolution: the environment variable wins, then the
/// per-user manager config directory. There is deliberately no search path.
fn resolve_provider_path(
    env_value: Option<&str>,
    config_dir: Option<&Path>,
) -> Option<PathBuf>
{
    if let Some(value) = env_value.map(str::trim).filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(value));
    }
    return config_dir.map(|directory| directory.join("providers").join(VFS_PROVIDER_DLL));
}

pub(crate) fn provider_path() -> Option<PathBuf>
{
    let env_value = env::var(VFS_PROVIDER_ENV).ok();
    let config_dir = crate::settings::manager_config_directory();
    return resolve_provider_path(env_value.as_deref(), config_dir.as_deref());
}

/// Enforce an optional pinned hash. No expected hash means the user has not
/// pinned one; a set hash must match before LoadLibraryW runs.
fn hash_gate(expected: Option<&str>, actual: Option<&str>) -> Result<(), String>
{
    let Some(expected) = expected else {
        return Ok(());
    };
    match actual
    {
        Some(actual) if actual == expected => Ok(()),
        Some(actual) => Err(format!(
            "provider hash {actual} does not match the configured vfs_provider_sha256 {expected}; refusing to load"
        )),
        None => Err(
            "the provider could not be hashed; refusing to load because vfs_provider_sha256 is set"
                .to_string(),
        ),
    }
}

#[cfg(windows)]
fn load_abi_version(path: &Path) -> (Option<u32>, Option<u32>, Option<String>)
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let export = b"samm_vfs_abi_version\0";
    let capabilities_export = b"samm_vfs_capabilities\0";
    unsafe
    {
        let module = LoadLibraryW(wide.as_ptr());
        if module.is_null()
        {
            return (
                None,
                None,
                Some(format!(
                    "the provider could not be loaded: {}",
                    std::io::Error::last_os_error()
                )),
            );
        }
        let procedure = GetProcAddress(module, export.as_ptr());
        if procedure.is_null()
        {
            FreeLibrary(module);
            return (
                None,
                None,
                Some("the provider does not export samm_vfs_abi_version".to_string()),
            );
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
        return (Some(version), Some(capabilities), None);
    }
}

/// Probe the provider without using it for a launch. Only an explicit path is
/// loaded; a missing DLL, a missing export, or an ABI mismatch is reported, and
/// the manager keeps native/COW available.
pub(crate) fn vfs_provider_status() -> VfsProviderStatus
{
    let Some(path) = provider_path() else {
        return VfsProviderStatus {
            available: false,
            path: String::new(),
            abi_version: None,
            expected_abi: VFS_ABI_VERSION,
            sha256: None,
            mount_supported: false,
            launch_supported: false,
            reason: Some("no provider path could be resolved".to_string()),
        };
    };
    let display = path.display().to_string();
    if !path.is_file()
    {
        return VfsProviderStatus {
            available: false,
            path: display,
            abi_version: None,
            expected_abi: VFS_ABI_VERSION,
            sha256: None,
            mount_supported: false,
            launch_supported: false,
            reason: Some(format!(
                "provider DLL not installed (expected {VFS_PROVIDER_DLL})"
            )),
        };
    }
    let sha256 = sha256_file(&path).ok();
    if let Err(reason) = hash_gate(crate::settings::vfs_provider_sha256(), sha256.as_deref())
    {
        return VfsProviderStatus {
            available: false,
            path: display,
            abi_version: None,
            expected_abi: VFS_ABI_VERSION,
            sha256,
            mount_supported: false,
            launch_supported: false,
            reason: Some(reason),
        };
    }
    #[cfg(windows)]
    {
        let (version, capabilities, error) = load_abi_version(&path);
        let capabilities = capabilities.unwrap_or(0);
        let available = version == Some(VFS_ABI_VERSION);
        return VfsProviderStatus {
            available,
            path: display,
            abi_version: version,
            expected_abi: VFS_ABI_VERSION,
            sha256,
            mount_supported: capabilities & VFS_CAP_MOUNT != 0,
            launch_supported: capabilities & VFS_CAP_LAUNCH != 0,
            reason: error.or_else(|| {
                version.and_then(|version| {
                    (version != VFS_ABI_VERSION).then(|| {
                        format!(
                            "provider ABI {version} does not match the expected {VFS_ABI_VERSION}"
                        )
                    })
                })
            }),
        };
    }
    #[cfg(not(windows))]
    {
        return VfsProviderStatus {
            available: false,
            path: display,
            abi_version: None,
            expected_abi: VFS_ABI_VERSION,
            sha256,
            mount_supported: false,
            launch_supported: false,
            reason: Some("the VFS provider is Windows-only".to_string()),
        };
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
