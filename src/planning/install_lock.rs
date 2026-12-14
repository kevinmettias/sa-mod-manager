use crate::prelude::*;

mod record_file;
mod owner_process;
mod claim;
mod recovery;

pub(crate) use self::record_file::read_install_lock;
use self::record_file::{install_lock_path, write_lock_fields, ensure_lock_parent};
use self::owner_process::{unknown_pid, is_lock_owner_running};
pub(crate) use self::claim::{acquire_install_lock, release_install_lock};
pub(crate) use self::recovery::{interrupted_install, recover_interrupted_install};

/// A record of the permanent install that currently holds the game folder.
///
/// Written when `apply_install_plan` begins and removed on success. If the
/// process dies before the record is removed, its presence marks an install
/// that was interrupted mid-transaction and can be rolled back with `recover`.
pub(crate) struct InstallLock
{
    pub(crate) txid: String,
    pub(crate) journal: PathBuf,
    pub(crate) pid: Option<u32>,
    /// Creation-time fingerprint of the owning process (Windows only). Lets the
    /// liveness check reject a recycled PID now belonging to another process.
    /// Absent in older locks and off Windows, where the plain PID check stands.
    pub(crate) pid_start: Option<u64>,
}

#[cfg(test)]
mod tests;
