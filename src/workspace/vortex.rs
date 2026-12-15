use crate::prelude::*;

mod download_listing;
mod download_name;
mod game_bucket;
mod download_import;
mod display_seeding;

use self::download_listing::{ExtensionFilter, list_vortex_downloads_from};
pub(crate) use self::download_listing::list_vortex_downloads;
use self::download_name::parse_vortex_file_name;
pub(crate) use self::game_bucket::{is_vortex_game_match, vortex_game_for_root};
pub(crate) use self::download_import::{
    VortexImportOptions, VortexImportReport, import_vortex_downloads,
};
#[cfg(test)]
use self::download_import::import_vortex_downloads_from;
use self::display_seeding::{VortexDisplayRequest, apply_vortex_display};
#[cfg(test)]
use self::display_seeding::{is_name_match, reconcile_hosted_record};

/// One archive in Vortex's downloads tree, with the game bucket it came from
/// and the best-effort Nexus identity encoded in its Vortex/Nexus file name.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VortexDownload
{
    pub(crate) game_id: String,
    pub(crate) file_name: String,
    pub(crate) path: String,
    pub(crate) bytes: u64,
    pub(crate) display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nexus_mod_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nexus_domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct VortexStatus
{
    pub(crate) root: String,
    pub(crate) downloads_root: String,
    pub(crate) exists: bool,
    pub(crate) downloads: usize,
    pub(crate) by_game: BTreeMap<String, usize>,
}

/// Vortex keeps downloads under `%APPDATA%\Vortex\downloads`; tests can point
/// `VORTEX_DATA_ROOT` at a fixture.
pub(crate) fn vortex_data_root() -> Option<PathBuf>
{
    if let Some(root) = std::env::var_os("VORTEX_DATA_ROOT")
    {
        return Some(PathBuf::from(root));
    }
    let appdata = std::env::var_os("APPDATA")?;
    return Some(PathBuf::from(appdata).join("Vortex"));
}

pub(crate) fn vortex_downloads_root() -> Option<PathBuf>
{
    return vortex_data_root().map(|root| root.join("downloads"));
}

pub(crate) fn vortex_status() -> VortexStatus
{
    let Some(root) = vortex_data_root()
    else
    {
        return VortexStatus::default();
    };
    let downloads_root = root.join("downloads");
    let downloads = list_vortex_downloads(false).unwrap_or_default();
    let mut by_game: BTreeMap<String, usize> = BTreeMap::new();
    for download in &downloads
    {
        let count = by_game.entry(download.game_id.clone()).or_insert(0);
        *count = count.saturating_add(1);
    }
    return VortexStatus {
        root: root.display().to_string(),
        downloads_root: downloads_root.display().to_string(),
        exists: downloads_root.is_dir(),
        downloads: downloads.len(),
        by_game,
    };
}

#[cfg(test)]
mod tests;
