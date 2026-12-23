//! Save-file modification times: recording them with a manifest, keeping them
//! in a deterministic recency order, and restoring them when a revision is
//! materialized into a live folder.
//!
//! GTA IV picks the save to load at startup by the file with the newest
//! modification time. The Rockstar Launcher's cloud-save sync rewrites a
//! changed save while swapping it in place, so every save it uploads in one
//! sync can end up with the same second for a modification time; a tie then
//! resolves to the lower slot number (for example the manual `SGTA404` over
//! the newer autosave `SGTA412`). Preserving the captured per-file times and
//! spacing tied GTA IV saves by their in-game timestamps keeps the save the
//! player actually made newest.

use super::{Path, PathBuf, SaveFileManifest, BTreeMap, AppError, ErrorContext, Duration, UNIX_EPOCH, fs};

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_iv_save::sample_save_bytes as sample_gta_iv_save_bytes;

type SaveRecencyKey = (u64, u64);

fn save_recency_plugin() -> Result<
    Option<crate::capabilities::package_store::ExternalPluginSpec>,
    AppError,
>
{
    return crate::capabilities::global_plugin_for_operation(
        crate::capabilities::PluginOperation::SaveRecency.id(),
    );
}

fn is_save_name(name: &str) -> bool
{
    let Some(plugin) = (match save_recency_plugin()
    {
        Ok(plugin) => plugin,
        Err(error) =>
        {
            crate::logging::log_warn!("{error}");
            return false;
        }
    })
    else
    {
        return false;
    };
    let payload = serde_json::json!({ "name": name });
    let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        Path::new("."),
        crate::capabilities::PluginOperation::SaveRecency.id(),
        &payload,
    )
    {
        Ok(response) => response,
        Err(error) =>
        {
            crate::logging::log_warn!("save recency plugin `{}` failed: {error}", plugin.id);
            return false;
        }
    };
    return response
        .get("is_save_name")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
}

fn recency_key(path: &Path, name: &str) -> Option<SaveRecencyKey>
{
    let Some(plugin) = (match save_recency_plugin()
    {
        Ok(plugin) => plugin,
        Err(error) =>
        {
            crate::logging::log_warn!("{error}");
            return None;
        }
    })
    else
    {
        return None;
    };
    let install_root = crate::reporting::containing_directory(path);
    let relative = path
        .strip_prefix(install_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let payload = serde_json::json!({
        "name": name,
        "path": relative,
    });
    let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        install_root,
        crate::capabilities::PluginOperation::SaveRecency.id(),
        &payload,
    )
    {
        Ok(response) => response,
        Err(error) =>
        {
            crate::logging::log_warn!("save recency plugin `{}` failed: {error}", plugin.id);
            return None;
        }
    };
    let key = response.get("key")?.as_array()?;
    let timer = key.first()?.as_u64()?;
    let date = key.get(1)?.as_u64()?;
    return Some((timer, date));
}

/// How far the newest save is placed above another save holding the same
/// recorded modification time. One second keeps the order strict even on
/// filesystems with second resolution.
pub(crate) const MTIME_STEP_NANOS: u64 = 1_000_000_000;

/// A file's modification time as nanoseconds since the Unix epoch.
pub(crate) fn file_mtime_nanos(path: &Path) -> Option<u64>
{
    let metadata = fs::metadata(path).ok()?;
    return metadata
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX));
}

/// The modification time each file in `files` should have in the live root.
///
/// Recorded times are kept. When GTA IV save files share the newest recorded
/// time, the one that is newest by its in-game state (or by slot when the
/// header cannot be read) is moved one second later; no other file is
/// touched. Moving only the newest save keeps the folder's files at the times
/// the Rockstar Launcher last synced (with the newest save uploaded again at
/// worst, which still leaves it newest), while lowering an older save would
/// make the launcher upload that older save and date it later than the real
/// newest one.
///
/// `fallback_base` supplies the live file's own time for a legacy manifest
/// written before times were recorded, and `default_base` anchors legacy save
/// files that have neither.
pub(crate) fn effective_mtimes<F, G>(
    files: &[&SaveFileManifest],
    fallback_base: F,
    source_for: G,
    default_base: Option<u64>,
) -> BTreeMap<String, u64>
where
    F: Fn(&SaveFileManifest) -> Option<u64>,
    G: Fn(&SaveFileManifest) -> Option<PathBuf>,
{
    let mut result = BTreeMap::new();
    let mut save_files: Vec<(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> = Vec::new();
    for file in files
    {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        let base = file.mtime_unix_nanos.or_else(|| fallback_base(file));
        if is_save_name(name)
        {
            let key = source_for(file).and_then(|source| recency_key(&source, name));
            save_files.push((file, base, key));
        }
        else if let Some(base) = base
        {
            result.insert(file.path.clone(), base);
        }
    }
    let Some(latest) = save_files.iter().filter_map(|entry| entry.1).max() else
    {
        let mut untimed: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
            save_files.iter().collect();
        untimed.sort_by(|left, right| {
            return right
                .2
                .cmp(&left.2)
                .then_with(|| right.0.path.cmp(&left.0.path));
        });
        let Some(base) = default_base else
        {
            return result;
        };
        for (position, entry) in untimed.into_iter().enumerate()
        {
            let offset = u64::try_from(position).unwrap_or(u64::MAX).saturating_mul(MTIME_STEP_NANOS);
            result.insert(entry.0.path.clone(), base.saturating_sub(offset));
        }
        return result;
    };
    for entry in &save_files
    {
        if let Some(base) = entry.1
        {
            result.insert(entry.0.path.clone(), base);
        }
    }
    let mut tied: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
        save_files.iter().filter(|entry| entry.1 == Some(latest)).collect();
    if tied.len() > 1
    {
        tied.sort_by(|left, right| {
            return right
                .2
                .cmp(&left.2)
                .then_with(|| right.0.path.cmp(&left.0.path));
        });
        if let Some(winner) = tied.first()
        {
            if let Some(updated) = result.get_mut(&winner.0.path)
            {
                *updated = latest.saturating_add(MTIME_STEP_NANOS);
            }
        }
    }
    let mut untimed: Vec<&(&SaveFileManifest, Option<u64>, Option<SaveRecencyKey>)> =
        save_files.iter().filter(|entry| entry.1.is_none()).collect();
    untimed.sort_by(|left, right| {
        return right
            .2
            .cmp(&left.2)
            .then_with(|| right.0.path.cmp(&left.0.path));
    });
    let mut previous = latest;
    for entry in untimed
    {
        let effective = match default_base
        {
            Some(base) if base < previous => base,
            _ => previous.saturating_sub(MTIME_STEP_NANOS),
        };
        previous = effective;
        result.insert(entry.0.path.clone(), effective);
    }
    return result;
}

/// Give the files a manifest names the modification times the manifest
/// records. Used after a session's capture to put the ordered times back on
/// live saves the Rockstar Launcher's cloud sync rewrote in place.
pub(crate) fn apply_manifest_timestamps(root: &Path, manifest: &super::SaveRootManifest) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        let Some(nanos) = file.mtime_unix_nanos else
        {
            continue;
        };
        if super::is_unowned_save_path(&file.path)
        {
            continue;
        }
        let path = root.join(&file.path);
        if path.is_file()
        {
            set_file_mtime_nanos(&path, nanos)?;
        }
    }
    return Ok(());
}

/// Put a file's modification time at `nanos` (Unix epoch nanoseconds), leaving
/// it untouched when it already holds exactly that time. A read-only save is
/// made writable for the timestamp update, as restoring its bytes does.
pub(crate) fn set_file_mtime_nanos(path: &Path, nanos: u64) -> Result<(), AppError>
{
    if file_mtime_nanos(path) == Some(nanos)
    {
        return Ok(());
    }
    let target = UNIX_EPOCH
        .checked_add(Duration::from_nanos(nanos))
        .ok_or_else(|| AppError::Tool(format!("invalid modification time {nanos} for {}", path.display())))?;
    let apply = || -> std::io::Result<()> {
        return fs::File::options()
            .write(true)
            .open(path)?
            .set_modified(target);
    };
    if apply().is_err()
    {
        sa_mod_manager_file_system::clear_read_only(path)
            .with_context(|| format!("make {} writable", path.display()))?;
        apply().with_context(|| format!("set the modification time of {}", path.display()))?;
    }
    return Ok(());
}
