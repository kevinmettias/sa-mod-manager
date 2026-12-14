//! What the status probe reports: whether a user-installed provider resolves, passes its hash pin, and loads with the expected ABI and capability bits.

use super::hash_pin::hash_gate;
#[cfg(windows)]
use super::abi_probe::load_abi_version;
use super::location::VFS_PROVIDER_DLL;
use super::{Serialize, provider_path, VFS_ABI_VERSION, sha256_file};

pub(super) const VFS_CAP_MOUNT: u32 = 1 << 0;

pub(super) const VFS_CAP_LAUNCH: u32 = 1 << 1;

pub(super) const VFS_CAP_WRITE_ISOLATION: u32 = 1 << 2;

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
    /// Writes are redirected to a manager-controlled overwrite directory.
    pub(crate) write_isolation_supported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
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
            write_isolation_supported: false,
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
            write_isolation_supported: false,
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
            write_isolation_supported: false,
            reason: Some(reason),
        };
    }
    #[cfg(windows)]
    {
        let abi = load_abi_version(&path);
        let version = abi.version;
        let capabilities = abi.capabilities.unwrap_or(0);
        let error = abi.error;
        let available = version == Some(VFS_ABI_VERSION);
        return VfsProviderStatus {
            available,
            path: display,
            abi_version: version,
            expected_abi: VFS_ABI_VERSION,
            sha256,
            mount_supported: capabilities & VFS_CAP_MOUNT != 0,
            launch_supported: capabilities & VFS_CAP_LAUNCH != 0,
            write_isolation_supported: capabilities & VFS_CAP_WRITE_ISOLATION != 0,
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
    return {
        return VfsProviderStatus {
            available: false,
            path: display,
            abi_version: None,
            expected_abi: VFS_ABI_VERSION,
            sha256,
            mount_supported: false,
            launch_supported: false,
            write_isolation_supported: false,
            reason: Some("the VFS provider is Windows-only".to_string()),
        };
    };
}
