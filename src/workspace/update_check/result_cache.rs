//! The per-mod update result cache and its summary index: writing, reading, and dropping results that no longer describe the installed mod.

use super::{log_warn, Deserialize, Path, state_directory, safe_name, fs, UpdateCheckItem, write_text_atomic, BTreeMap, unix_now, read_capped, MAX_CONTROL_FILE_BYTES, read_mod_config_json, installed_release_version, recorded_version, PathBuf};

/// Drop a mod's cached update result and rewrite the summary index, so no
/// badge or panel reports a result for a version the mod no longer has.
pub(crate) fn forget_update_cache(game_root: &Path, mod_id: &str)
{
    forget_cached_result(game_root, mod_id);
    write_cache_index(game_root);
}

/// Drop a mod's cached update result: it no longer describes the mod (its
/// checks are pinned, ignored or without a source, or the version it compared
/// has since been replaced). The summary index is rewritten by the caller,
/// or by [`forget_update_cache`].
pub(super) fn forget_cached_result(game_root: &Path, mod_id: &str)
{
    let path = state_directory(game_root)
        .join("update")
        .join("cache")
        .join(format!("{}.json", safe_name(mod_id)));
    if path.is_file()
        && let Err(err) = fs::remove_file(&path)
    {
        log_warn!("could not drop the cached update result for {mod_id}: {err}");
    }
}

pub(super) fn write_cache(game_root: &Path, item: &UpdateCheckItem)
{
    let dir = state_directory(game_root).join("update").join("cache");
    if let Err(err) = fs::create_dir_all(&dir)
    {
        log_warn!("could not create update cache directory: {err}");
        return;
    }
    let path = dir.join(format!("{}.json", safe_name(&item.mod_id)));
    let body = serde_json::json!({
        "version": 1,
        "checked_unix": item.checked_unix,
        "item": item,
    });
    let Ok(text) = serde_json::to_string_pretty(&body) else {
        return;
    };
    if let Err(err) = write_text_atomic(&path, &format!("{text}\n"))
    {
        log_warn!("could not write update cache {}: {err}", path.display());
    }
}

#[derive(Deserialize)]
pub(super) struct UpdateCacheFile
{
    pub(super) item: UpdateCheckItem,
}

#[derive(Deserialize)]
pub(super) struct UpdateIndexFile
{
    #[serde(default)]
    pub(super) version: u32,
    #[serde(default)]
    pub(super) items: BTreeMap<String, UpdateCheckItem>,
}

/// Summarize the last complete check in one file so the UI can load all badges
/// with a single read. The per-mod cache files remain authoritative and are
/// still written for incremental checks.
pub(super) fn write_cache_index(game_root: &Path)
{
    let cache = read_update_cache_from_files(game_root);
    let body = serde_json::json!({
        "version": 1,
        "generated_unix": unix_now(),
        "items": cache,
    });
    let Ok(text) = serde_json::to_string_pretty(&body) else {
        return;
    };
    let path = cache_index_path(game_root);
    if let Some(parent) = path.parent()
        && let Err(err) = fs::create_dir_all(parent)
    {
        log_warn!("could not create the update index directory: {err}");
        return;
    }
    if let Err(err) = write_text_atomic(&path, &format!("{text}\n"))
    {
        log_warn!("could not write the update index: {err}");
    }
}

/// Read the last `update check` results for every mod. A missing or malformed
/// cache file is skipped; the UI simply shows no badge for that mod.
pub(crate) fn read_update_cache(
    game_root: &Path,
) -> BTreeMap<String, UpdateCheckItem>
{
    // The index written at the end of the last check is the fast path; the
    // per-mod files are the fallback (and what incremental checks update).
    let mut items = match read_capped(&cache_index_path(game_root), MAX_CONTROL_FILE_BYTES)
        .ok()
        .and_then(|text| serde_json::from_str::<UpdateIndexFile>(&text).ok())
        .filter(|index| index.version == 1)
    {
        Some(index) => index.items,
        None => read_update_cache_from_files(game_root),
    };
    // A result names the installed version it compared. Once the mod is at
    // another version (an earlier one restored, a newer one imported, a
    // profile bundle restored) or gone, the result describes nothing
    // installed. Checking here holds for every writer, instead of each one
    // having to remember to drop the cache.
    items.retain(|_, item| is_cached_result_current(game_root, item));
    return items;
}

/// Whether a cached result still describes the mod as installed.
pub(super) fn is_cached_result_current(game_root: &Path, item: &UpdateCheckItem) -> bool
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(&item.mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return false;
    };
    return installed_release_version(&config) == recorded_version(item.current_version.as_deref());
}

pub(super) fn cache_index_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("update")
        .join("index.json");
}

pub(super) fn read_update_cache_from_files(
    game_root: &Path,
) -> BTreeMap<String, UpdateCheckItem>
{
    let directory = state_directory(game_root)
        .join("update")
        .join("cache");
    let mut cache = BTreeMap::new();
    let Ok(entries) = fs::read_dir(&directory) else {
        return cache;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<UpdateCacheFile>(&text) else {
            continue;
        };
        cache.insert(file.item.mod_id.clone(), file.item);
    }
    return cache;
}
