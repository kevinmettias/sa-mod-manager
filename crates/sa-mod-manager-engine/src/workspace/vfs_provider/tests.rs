//! Tests for provider path resolution, hash pinning and the status probe.

use super::*;
use super::location::{resolve_provider_path, VFS_PROVIDER_DLL};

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
