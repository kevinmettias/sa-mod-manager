//! Listing a save folder's slots for each game's naming: GTA SA slots, Rockstar profile saves and Saints Row saves.

use super::super::saves_reconstruction::is_save_slot_name;
use super::{Serialize, Path, AppError, ErrorContext, fs, GameAdapterId, collect_files_recursive, OsStr, UNIX_EPOCH};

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
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut saves = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_save_slot_name(&name)
        {
            continue;
        }
        let path = entry.path();
        let metadata = entry.metadata()?;
        saves.push(SaveFile {
            slot: save_slot(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.name.cmp(&right.name));
    return Ok(saves);
}

pub(crate) fn scan_saves_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<SaveFile>, AppError>
{
    let kind = adapter
        .map(|adapter| adapter.save_scan_kind())
        .unwrap_or(crate::game::SaveScanKind::Generic);
    return match kind
    {
        crate::game::SaveScanKind::Star(prefix) => scan_rstar_saves(root, prefix),
        crate::game::SaveScanKind::SaintsRow2 => scan_saints_row2_saves(root),
        crate::game::SaveScanKind::SaintsRow3 => scan_saints_row3_saves(root),
        crate::game::SaveScanKind::Generic => scan_saves(root),
    };
}

/// Rockstar profile saves: `SGTA4xx` (GTA IV/EFLC) and `SGTA5xxx` (GTA V) live
/// under `Profiles/<id>/`, so the scan is recursive.
pub(super) fn scan_rstar_saves(root: &Path, prefix: &str) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !is_rstar_save_name(&name, prefix)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: rstar_save_slot(&name, prefix),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

pub(super) fn is_rstar_save_name(name: &str, prefix: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with(prefix)
        && lower.len() > prefix.len()
        && lower[prefix.len()..].chars().all(|character| character.is_ascii_digit());
}

pub(super) fn rstar_save_slot(name: &str, prefix: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix(prefix)?;
    return digits.parse::<u32>().ok();
}

/// Saints Row 2 saves are `*.bbsave` files beside `profile.dat`/`settings.dat`
/// under `%LOCALAPPDATA%\THQ\Saints Row 2`.
pub(super) fn scan_saints_row2_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !name.to_ascii_lowercase().ends_with(".bbsave")
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Saints Row 3/Remastered saves are `*.sr3s_pc` (Remastered) or `*.sr3s`
/// files inside the Steam cloud `remote` folder.
pub(super) fn scan_saints_row3_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".sr3s_pc") || lower.ends_with(".sr3s"))
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

pub(super) fn save_slot(name: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix("gtasasf")?.strip_suffix(".b")?;
    return digits.parse::<u32>().ok();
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

/// Whether a file name is one of this game's save slots, by the naming the
/// scans above use; with no adapter known, every file counts.
pub(crate) fn is_save_file_name(name: &str, adapter: Option<GameAdapterId>) -> bool
{
    let Some(adapter) = adapter else {
        return true;
    };
    let lower = name.to_ascii_lowercase();
    return match adapter.save_scan_kind()
    {
        crate::game::SaveScanKind::Star(prefix) => is_rstar_save_name(name, prefix),
        crate::game::SaveScanKind::SaintsRow2 => lower.ends_with(".bbsave"),
        crate::game::SaveScanKind::SaintsRow3 => lower.ends_with(".sr3s_pc") || lower.ends_with(".sr3s"),
        crate::game::SaveScanKind::Generic => is_save_slot_name(name),
    };
}
