//! The optional, user-installed USVFS-based VFS provider: where it is looked for, whether it may be loaded, and the C ABI the manager drives it through.
use crate::prelude::*;

mod location;
mod hash_pin;
mod abi_probe;
mod status;
#[cfg(windows)]
pub(crate) mod api;
#[cfg(test)]
mod tests;

pub(crate) use self::location::provider_path;
use self::hash_pin::hash_gate;
pub(crate) use self::status::vfs_provider_status;

/// Kept in sync with `include/samm_vfs_usvfs.h` in the provider repository.
pub(crate) const VFS_ABI_VERSION: u32 = 4;

#[cfg(windows)]
pub(crate) const VFS_MOUNT_CREATE_TARGET: u32 = 1;
