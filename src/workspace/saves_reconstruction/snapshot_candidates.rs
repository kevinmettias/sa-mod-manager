//! Which files in a save folder each game's snapshot kind takes.

use crate::prelude::{
    AppError, ErrorContext, OsStr, Path, PathBuf,
    GameAdapterId, collect_files_recursive, fs,
};

pub(crate) fn snapshot_candidates_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<PathBuf>, AppError>
{
    let kind = adapter
        .map(|adapter| adapter.save_snapshot_kind())
        .unwrap_or(crate::game::SaveSnapshotKind::Generic);
    return match kind
    {
        crate::game::SaveSnapshotKind::SaintsRow2 =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.ends_with(".bbsave") || name == "profile.dat" || name == "settings.dat"
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::SaintsRow3 =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.ends_with(".sr3s_pc") || name.ends_with(".sr3s")
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::RockstarProfile =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    // Normalize separators: Windows paths use backslashes, and
                    // the save folder is detected by its `Profiles/<id>` segment.
                    let lower = path
                        .to_string_lossy()
                        .replace('\\', "/")
                        .to_ascii_lowercase();
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    lower.contains("/profiles/") || name == "controlmap.dat"
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::Generic => snapshot_candidates(root),
    };
}

fn snapshot_candidates(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut files = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let selected = is_save_slot_name(&name)
            || lower == "gta_sa.set"
            || (lower.starts_with("gta_sa") && lower.ends_with(".set"))
            || (lower.starts_with("repairgtasaveextender") && lower.ends_with(".dat"));
        if selected && entry.metadata()?.is_file()
        {
            files.push(entry.path());
        }
    }
    files.sort();
    return Ok(files);
}

pub(crate) fn is_save_slot_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with("gtasasf") && lower.ends_with(".b");
}
