
pub(crate) fn append_jsonl(path: &Path, value: &serde_json::Value) -> Result<(), AppError>
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let line = serde_json::to_string(value)
        .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    return Ok(());
}

/// Read the provenance JSONL, newest last. Malformed lines are skipped. A
/// snapshot entry is annotated with `available`: retention prunes old snapshot
/// directories but the provenance log is append-only, so a listed snapshot may
/// no longer exist and must not look restorable.
pub(crate) fn save_history(game_root: &Path) -> Vec<serde_json::Value>
{
    let path = provenance_path(game_root, "saves.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    return text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|mut value| {
            annotate_snapshot_availability(&mut value);
            value
        })
        .collect();
}

fn annotate_snapshot_availability(value: &mut serde_json::Value)
{
    if value.get("kind").and_then(serde_json::Value::as_str) != Some("snapshot")
    {
        return;
    }
    let Some(directory) = value.get("directory").and_then(serde_json::Value::as_str) else {
        return;
    };
    let availability = if Path::new(directory).is_dir()
    {
        Availability::Present
    }
    else
    {
        Availability::Missing
    };
    insert_availability(value, availability);
}

/// Whether a save directory exists on disk.
enum Availability
{
    Present,
    Missing,
}

/// Record the availability flag on the entry object.
fn insert_availability(value: &mut serde_json::Value, availability: Availability)
{
    if let Some(object) = value.as_object_mut()
    {
        object.insert(
            "available".to_string(),
            serde_json::Value::Bool(matches!(availability, Availability::Present)),
        );
    }
}

/// Save-restore provenance, newest last. An entry recorded before kinds were
/// written (and carrying a `restored` count) is a completed restore.
pub(crate) fn restore_history(game_root: &Path) -> Vec<serde_json::Value>
{
    let path = provenance_path(game_root, "restores.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    return text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|mut value| {
            if value.get("kind").is_none()
            {
                if let Some(object) = value.as_object_mut()
                {
                    object.insert(
                        "kind".to_string(),
                        serde_json::Value::String("restored".to_string()),
                    );
                }
            }
            value
        })
        .collect();
}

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

#[cfg(test)]
mod restore_history_tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn a_legacy_restore_record_gains_a_kind()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-restore-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = provenance_path(&root, "restores.jsonl");
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        // Recorded before kinds existed: the presence of `restored` marks it.
        fs::write(&path, "{\"version\":1,\"snapshot\":\"x\",\"restored\":1}\n")
            .fixture("write fixture");
        let history = restore_history(&root);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["kind"], serde_json::json!("restored"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
