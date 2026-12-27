use crate::prelude::*;

mod provider_capabilities;
mod provider_probe;
mod profile_launch;
mod save_selection;
mod overwrite_root;
mod process_wait;
mod drift_verification;
#[cfg(windows)]
mod edited_archives;
#[cfg(windows)]
mod overlay_staging;
mod argument_quoting;

use self::provider_capabilities::{CAP_MOUNT, CAP_LAUNCH, CAP_WRITE_ISOLATION};
pub use self::provider_probe::probe_vfs_provider;
#[cfg(windows)]
pub use self::profile_launch::{VfsLaunchOptions, launch_profile_via_vfs};
#[cfg(windows)]
pub use self::profile_launch::VfsLaunchReport;
#[cfg(windows)]
use self::save_selection::{pick_save_set, save_roots_for_launch};
use self::save_selection::SaveManagement;
#[cfg(windows)]
use self::overwrite_root::vfs_overwrite_root;
use self::process_wait::wait_for_process;
#[cfg(windows)]
use self::drift_verification::{hash_file_overlays, verify_vfs_drift};
#[cfg(windows)]
use self::edited_archives::archives_changed_in_play;
#[cfg(windows)]
use self::overlay_staging::StagedOverlay;
#[cfg(windows)]
use self::argument_quoting::provider_arguments;

#[cfg(test)]
#[cfg(windows)]
mod tests;
