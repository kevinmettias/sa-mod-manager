//! Listing a save folder's slots: one scan per save strategy kind, matching names with the shared `SaveScanKind` predicate.

use super::{Serialize, Path, AppError, ErrorContext, fs, GameAdapterId, collect_files_recursive, OsStr, UNIX_EPOCH};
use crate::game::SaveScanKind;
use crate::prelude::{SaveRules, SaveSpec};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFile
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) mtime_unix: u64,
    pub(crate) slot: Option<u32>,
}

/// Save slots under `root` (`GTASAsf*.b`), sorted by name.
pub(crate) fn scan_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    return scan_saves_by_kind(root, SaveScanKind::Generic);
}

pub(crate) fn scan_saves_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<SaveFile>, AppError>
{
    return scan_saves_for_rules(root, adapter.map(SaveRules::Adapter).as_ref());
}

/// Scan `root` using resolved save rules: a compiled adapter's strategy or an
/// external package's saves specification. With no rules, the historical SA
/// layout applies.
pub(crate) fn scan_saves_for_rules(
    root: &Path,
    rules: Option<&SaveRules>,
) -> Result<Vec<SaveFile>, AppError>
{
    return match rules
    {
        None => scan_saves_by_kind(root, SaveScanKind::Generic),
        Some(SaveRules::Adapter(adapter)) => scan_saves_by_kind(root, adapter.save_scan_kind()),
        Some(SaveRules::Package(spec)) => scan_package_saves(root, spec),
    };
}

fn scan_package_saves(root: &Path, spec: &SaveSpec) -> Result<Vec<SaveFile>, AppError>
{
    let paths = if spec.recursive
    {
        collect_files_recursive(root)?
    }
    else
    {
        flat_files(root)?
    };
    let mut saves = Vec::new();
    for path in paths
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !spec.matches_file_name(&name)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: spec.slot_for_file_name(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Rockstar profile saves (`SGTA4xx`, `SGTA5xxx`), Saints Row saves
/// (`*.bbsave`, `*.sr3s_pc`/`*.sr3s`) live under subfolders, so those kinds
/// scan recursively; the generic GTA SA layout is a flat folder.
fn scan_saves_by_kind(root: &Path, kind: SaveScanKind) -> Result<Vec<SaveFile>, AppError>
{
    let paths = match kind
    {
        SaveScanKind::Generic => flat_files(root)?,
        SaveScanKind::Star(_) | SaveScanKind::SaintsRow2 | SaveScanKind::SaintsRow3 =>
        {
            collect_files_recursive(root)?
        }
    };
    let mut saves = Vec::new();
    for path in paths
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !kind.matches_file_name(&name)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: kind.slot_for(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    if kind == SaveScanKind::Generic
    {
        saves.sort_by(|left, right| left.name.cmp(&right.name));
    }
    else
    {
        saves.sort_by(|left, right| left.path.cmp(&right.path));
    }
    return Ok(saves);
}

fn flat_files(root: &Path) -> Result<Vec<std::path::PathBuf>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut paths = Vec::new();
    for entry in entries
    {
        paths.push(entry?.path());
    }
    return Ok(paths);
}

fn save_slot(name: &str) -> Option<u32>
{
    return SaveScanKind::Generic.slot_for(name);
}

pub(super) fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// Whether a file name is one of this game's save slots, by the shared
/// `SaveScanKind` predicate the scans also use; with no adapter known, every
/// file counts.
pub(crate) fn is_save_file_name(name: &str, adapter: Option<GameAdapterId>) -> bool
{
    let Some(adapter) = adapter else {
        return true;
    };
    return adapter.is_save_file_name(name);
}

/// Whether `name` is a save under resolved rules; with no rules, every file
/// counts as before.
pub(crate) fn is_save_file_name_for_rules(name: &str, rules: Option<&SaveRules>) -> bool
{
    let Some(rules) = rules else
    {
        return true;
    };
    return rules.matches_file_name(name);
}
