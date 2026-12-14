//! Capability bits a VFS provider reports: mount, launch and write isolation.


pub(super) const CAP_MOUNT: u32 = 1 << 0;

pub(super) const CAP_LAUNCH: u32 = 1 << 1;

pub(super) const CAP_WRITE_ISOLATION: u32 = 1 << 2;
