//! The persisted catalog of external discoveries, merged by provider and URL.

use super::{Serialize, Deserialize, Path, AppError, read_capped, MAX_CONTROL_FILE_BYTES, ExternalPackageEntry, unix_now, fs, write_text_atomic, PathBuf, state_directory};
use std::collections::BTreeSet;

pub(crate) fn read_storefront_catalog(
    game_root: &Path,
) -> Result<StorefrontCatalog, AppError>
{
    let path = catalog_path(game_root);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(StorefrontCatalog {
            version: 1,
            updated_unix: 0,
            entries: Vec::new(),
        });
    };
    let mut catalog: StorefrontCatalog = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid storefront catalog: {err}")))?;
    if catalog.version == 0
    {
        catalog.version = 1;
    }
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for entry in &catalog.entries
    {
        if !seen.insert((entry.provider.clone(), entry.url.clone()))
        {
            return Err(AppError::Usage(format!(
                "storefront catalog declares `{}` `{}` more than once",
                entry.provider, entry.url
            )));
        }
    }
    return Ok(catalog);
}

/// Persisted catalog of external discoveries, merged by provider and URL.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct StorefrontCatalog
{
    pub(crate) version: u32,
    pub(crate) updated_unix: u64,
    pub(crate) entries: Vec<ExternalPackageEntry>,
}

/// Merge external results into the catalog. The key is provider plus URL; a
/// later observation refreshes the descriptive fields rather than duplicating
/// the entry.
pub(crate) fn save_external_catalog(
    game_root: &Path,
    entries: &[ExternalPackageEntry],
) -> Result<StorefrontCatalog, AppError>
{
    let mut catalog = read_storefront_catalog(game_root)?;
    for entry in entries
    {
        if let Some(existing) = catalog.entries.iter_mut().find(|existing| {
            existing.provider == entry.provider && existing.url == entry.url
        })
        {
            *existing = entry.clone();
        }
        else
        {
            catalog.entries.push(entry.clone());
        }
    }
    catalog.entries.sort_by(|left, right| {
        right
            .stars
            .cmp(&left.stars)
            .then_with(|| right.downloads.cmp(&left.downloads))
            .then_with(|| left.name.cmp(&right.name))
    });
    catalog.version = 1;
    catalog.updated_unix = unix_now();
    let path = catalog_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&catalog)
        .map_err(|err| AppError::Tool(format!("serialize storefront catalog: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(catalog);
}

pub(super) fn catalog_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("storefront")
        .join("catalog.json");
}
