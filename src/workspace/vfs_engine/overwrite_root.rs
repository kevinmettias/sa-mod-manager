//! The per-profile create-target (overwrite) root outside the game root.

use super::{Path, PathBuf, normalize_path, safe_name};

/// A fingerprint name uses 16 leading hash characters.
pub(super) const FINGERPRINT_PREFIX_BYTES: usize = 16;

/// The per-profile create-target (overwrite) root. It must live outside the
/// game root: a create-target mount whose source sits under a virtualized
/// directory is itself virtualized again, so new files redirect into their own
/// subtree instead of reaching disk (observed with ModLoader's log file). The
/// overwrite is manager cache, not game data, so it belongs beside the manager
/// configuration.
#[cfg(windows)]
pub(super) fn vfs_overwrite_root(game_root: &Path, profile_name: &str) -> PathBuf
{
    let canonical = normalize_path(&game_root.display().to_string());
    let fingerprint =
        super::super::content_identity::sha256_bytes(canonical.to_ascii_lowercase().as_bytes());
    // `sha256_bytes` returns `sha256:<hex>`; the prefix cannot be a path segment.
    let fingerprint = fingerprint.strip_prefix("sha256:").unwrap_or(&fingerprint);
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base
        .join("vfs-overwrite")
        .join(&fingerprint[..FINGERPRINT_PREFIX_BYTES])
        .join(safe_name(profile_name));
}
