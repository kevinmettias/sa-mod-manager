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
                    // The Rockstar launcher's own record of its last cloud
                    // sync is not a save: put back by a snapshot restore under
                    // the running launcher, it made every save a conflict.
                    (lower.contains("/profiles/") || name == "controlmap.dat")
                        && !super::super::save_sets::is_cloud_sync_path(&name)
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

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_rockstar_snapshot_takes_the_profile_but_not_the_launchers_sync_record()
    {
        // A snapshot took everything under `Profiles/`, so restoring one put
        // an old `cloudsavedata.dat` back under the Rockstar launcher.
        let root = std::env::temp_dir().join(format!("sa-mod-manager-rockstar-snapshot-{}", std::process::id()));
        let profile = root.join("Profiles").join("C3BFDF1A");
        fs::create_dir_all(&profile).fixture("profile folder");
        for name in ["SGTA400", "ProfileSettings", "cloudsavedata.dat"]
        {
            fs::write(profile.join(name), b"x").fixture("profile file");
        }
        let names: Vec<String> = snapshot_candidates_for_adapter(&root, Some(GameAdapterId::GtaIv))
            .fixture("candidates")
            .iter()
            .filter_map(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
            .collect();
        assert!(names.contains(&"SGTA400".to_string()) && names.contains(&"ProfileSettings".to_string()), "{names:?}");
        assert!(!names.contains(&"cloudsavedata.dat".to_string()), "{names:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
