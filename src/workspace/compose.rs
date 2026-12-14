mod package_assembly;
mod plan_document;
mod command_line;
mod config_listing;
mod output_containment;
mod provenance;
mod profile_content;
mod asset_listing;

pub(crate) use self::package_assembly::compose_package;
pub(crate) use self::plan_document::{compose_plan_document, read_compose_plan};
pub(crate) use self::command_line::compose_command_line;
pub(crate) use self::config_listing::{ConfigFilter, ProfileConfig, list_profile_configs};
pub(crate) use self::output_containment::relative_target_path;
pub(crate) use self::profile_content::{profile_content_index, profile_mods};
pub(crate) use self::asset_listing::{AssetFilter, list_profile_assets};

use serde::Serialize;
use std::path::PathBuf;

/// One file selection for a composition: a target pattern and, optionally, the
/// mod whose copy to take (`None` takes the profile's winner).
#[derive(Clone, Debug)]
pub(crate) struct ComposePick
{
    /// A target pattern, or empty when `family` selects the pick.
    pub(crate) pattern: String,
    /// An adapter asset family (`texture`, `model`); the adapter decides which
    /// extensions belong to it.
    pub(crate) family: Option<String>,
    pub(crate) from: Option<String>,
    /// Targets this pick must leave out (normal maps, readmes, …), matched by
    /// the same pattern rules as `pattern`.
    pub(crate) skip: Vec<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ComposeOptions
{
    pub(crate) profile: String,
    pub(crate) output: PathBuf,
    pub(crate) picks: Vec<ComposePick>,
    /// Skip patterns applied to every pick (each pick may also carry its own).
    pub(crate) skips: Vec<String>,
    pub(crate) dry_run: bool,
}

/// One picked file, with its provenance: which mod it came from and where that
/// mod's copy lives.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ComposedFile
{
    pub(crate) target: String,
    pub(crate) mod_id: String,
    pub(crate) source: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ComposeReport
{
    pub(crate) profile: String,
    pub(crate) output: String,
    /// Machine-readable provenance, written beside the output folder so an
    /// imported composition never carries a stray payload file.
    pub(crate) manifest: String,
    pub(crate) files: Vec<ComposedFile>,
    /// Pick patterns that matched no content, or a `--from` mod that provides
    /// none of the matched targets.
    pub(crate) unmatched: Vec<String>,
    pub(crate) dry_run: bool,
}

#[cfg(test)]
mod tests;
