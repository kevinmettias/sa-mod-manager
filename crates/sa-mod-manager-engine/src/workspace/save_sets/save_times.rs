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
use crate::adapter_codecs::CodecSet;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::{PluginOperation, PluginScope, resolve_operation_plugin};

#[cfg(test)]
pub(crate) use sa_mod_manager_gta_iv_save::sample_save_bytes as sample_gta_iv_save_bytes;

type SaveRecencyKey = (u64, u64);

/// How one game's saves are ordered by what was played, read through the
/// recency plugin of its package. A game without one has no saves to order.
///
/// The order only settles which of several saves written together is newest, so
/// a plugin that fails is logged and never keeps saves from being captured or
/// restored.
pub(crate) struct SaveRecency
{
    plugin: Option<ExternalPluginSpec>,
}

/// One of several saves to choose the newest from.
pub(crate) struct DatedSave
{
    /// Where the save is, or was in the save folder; it ends in the file name.
    pub path: String,
    /// Seconds since the Unix epoch; zero when nothing recorded it.
    pub(crate) written_unix: u64,
    /// The file that has its bytes.
    pub content: PathBuf,
}

/// How far apart two files of one copy can be dated. A cloud client writes the
/// saves of one sync a second or so after each other, in any order; a player
/// needs longer from one save to the next.
const COPIED_WITHIN_SECONDS: u64 = 5;

/// Whether the dates of two saves can say nothing about which was played last,
/// because a restore or a cloud client wrote them in one go.
pub(crate) fn are_written_together(one_unix: u64, other_unix: u64) -> bool
{
    return one_unix.abs_diff(other_unix) <= COPIED_WITHIN_SECONDS;
}

impl SaveRecency
{
    /// The recency plugin of the game installed at `game_root`.
    pub fn for_game(game_root: &Path) -> Self
    {
        let scope = PluginScope::GameRoot(game_root);
        let plugin = resolve_operation_plugin(scope, PluginOperation::SaveRecency)
            .unwrap_or_else(|error| {
                crate::logging::log_warn!("saves written together are not ordered: {error}");
                return None;
            });
        return Self { plugin };
    }

    fn is_save_name(&self, name: &str) -> bool
    {
        let Some(response) = self.ask(Path::new("."), &serde_json::json!({ "name": name })) else
        {
            return false;
        };
        let answer = response.get("is_save_name").and_then(serde_json::Value::as_bool);
        if answer.is_none()
        {
            self.log_failure("the answer has no boolean `is_save_name`");
        }
        return answer.unwrap_or(false);
    }

    /// The in-game recency of a save, or `None` when its header does not say.
    fn key(&self, path: &Path, name: &str) -> Option<SaveRecencyKey>
    {
        let folder = crate::reporting::containing_directory(path);
        let relative = path
            .strip_prefix(folder)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let response = self.ask(folder, &serde_json::json!({ "name": name, "path": relative }))?;
        let key = response.get("key").filter(|key| return !key.is_null())?;
        let key = serde_json::from_value(key.clone());
        return key
            .inspect_err(|error| self.log_failure(&format!("the answer has a bad `key`: {error}")))
            .ok();
    }

    /// The save played last: the one dated latest. Of saves written together the
    /// game's own order decides, when each of them tells it. Otherwise it is the
    /// date, and for saves of one second (older revisions recorded no times)
    /// what the game says of those that tell it, then the name.
    pub fn newest<'s>(&self, saves: &'s [DatedSave]) -> Option<&'s DatedSave>
    {
        let mut by_date: Vec<&DatedSave> = saves.iter().collect();
        by_date.sort_by(|left, right| return right.written_unix.cmp(&left.written_unix));
        let together = by_date.chunk_by(|newer, older| return are_written_together(newer.written_unix, older.written_unix)).next()?;
        let latest = match together
        {
            [only] => return Some(only),
            _ => together.first()?.written_unix,
        };
        let keyed: Vec<(Option<SaveRecencyKey>, &DatedSave)> = together
            .iter()
            .map(|save| {
                let name = save.path.rsplit(['/', '\\']).next().unwrap_or(&save.path);
                return (self.key(&save.content, name), *save);
            })
            .collect();
        let is_each_told = keyed.iter().all(|(key, _)| return key.is_some());
        let newest = keyed
            .into_iter()
            .filter(|(_, save)| return is_each_told || save.written_unix == latest)
            .max_by_key(|(key, save)| return (*key, save.written_unix, save.path.clone()));
        return newest.map(|(_, save)| return save);
    }

    fn ask(&self, sandbox_root: &Path, payload: &serde_json::Value) -> Option<serde_json::Value>
    {
        let plugin = self.plugin.as_ref()?;
        let operation = PluginOperation::SaveRecency;
        return CodecSet::invoke_plugin(plugin, sandbox_root, operation.id(), payload)
            .inspect_err(|error| self.log_failure(&error.to_string()))
            .ok();
    }

    fn log_failure(&self, reason: &str)
    {
        if let Some(plugin) = &self.plugin
        {
            crate::logging::log_warn!("save recency plugin `{}`: {reason}", plugin.id);
        }
    }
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
    recency: &SaveRecency,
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
        if recency.is_save_name(name)
        {
            let key = source_for(file).and_then(|source| recency.key(&source, name));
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
