//! The on-disk bootstrap install record: its phase, its file rows, and how it is written.

use crate::prelude::AppError;
use crate::prelude::Deserialize;
use crate::prelude::Path;
use crate::prelude::Serialize;

/// The manifest's durable phase. `in_progress` is kept as the on-disk field
/// for older manifests; the type makes the two phases explicit at call sites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BootstrapState
{
    Installing,
    Installed,
}

impl BootstrapState
{
    pub(super) fn from_in_progress(in_progress: bool) -> Self
    {
        return if in_progress
        {
            Self::Installing
        }
        else
        {
            Self::Installed
        };
    }

    pub(super) fn is_in_progress(self) -> bool
    {
        return self == Self::Installing;
    }

    pub(super) fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Installing => "installing",
            Self::Installed => "installed",
        };
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct BootstrapManifest
{
    pub(super) version: u32,
    pub(super) mod_id: String,
    pub(super) installed_unix: u64,
    /// Written before the first file is touched and cleared only after every
    /// file is in place, so a crash mid-install leaves a recoverable record.
    #[serde(default)]
    pub(super) in_progress: bool,
    pub(super) files: Vec<BootstrapManifestFile>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct BootstrapManifestFile
{
    pub(super) destination: String,
    /// `copied` or `unchanged` at install time.
    pub(super) action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) backup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) sha256: Option<String>,
    /// The original was read-only; uninstall gives the attribute back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) read_only: bool,
}

pub(super) fn write_manifest(path: &Path, manifest: BootstrapManifest) -> Result<(), AppError>
{
    return super::super::transaction::Journal::new(path.to_path_buf())
        .write("bootstrap manifest", &manifest);
}
