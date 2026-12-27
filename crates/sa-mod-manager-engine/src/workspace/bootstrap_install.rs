use crate::prelude::Serialize;

mod manifest;
mod completion;
mod install;
mod uninstall;
mod status;
mod destination_owners;
mod rollback;
mod relative_paths;

use self::manifest::{BootstrapManifest, BootstrapManifestFile, BootstrapState, write_manifest};
pub use self::install::install_bootstrap;
pub use self::uninstall::uninstall_bootstrap;
pub use self::status::{BootstrapInstallStatus, collect_bootstrap_installs};
use self::destination_owners::{normalized_path, recorded_destination_owners};
use self::rollback::{UndoAction, undo_actions};
use self::relative_paths::{display_destination, state_relative};

/// Fixture values: the bootstrap uninstall under judgment is what this names.
#[cfg(test)]
const SAMPLE_ACTION_COUNT: usize = 2;

/// One file the install command touched, or would touch in a dry run.
#[derive(Clone, Debug, Serialize)]
pub struct BootstrapInstallAction
{
    pub destination: String,
    /// `copied`, `overwritten`, `unchanged`, `removed` or `restored`.
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BootstrapInstallReport
{
    pub mod_id: String,
    pub dry_run: bool,
    pub actions: Vec<BootstrapInstallAction>,
    /// Files deliberately not installed (the game executable or launcher).
    pub skipped: Vec<String>,
}

#[cfg(test)]
mod tests;
