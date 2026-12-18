//! The append-only provenance JSONL: recording current saves and reading save and restore history.

use crate::prelude::{
    AppError, ErrorContext, Path, PathBuf,
    ResolvedSavePolicy, fs, scan_saves_for_rules, state_directory, Write,
};

/// Record the current save files for a profile without a run. This makes a
/// manual launch (followed by `saves record`) answerable by `profile-for-save`.
pub(crate) fn record_current_saves(
    game_root: &Path,
    profile: &str,
    policy: &ResolvedSavePolicy,
) -> Result<usize, AppError>
{
    let Some(save_root) = &policy.save_root else {
        return Err(AppError::Usage(
            "no save root resolved; set save_root or pass --save-root".to_string(),
        ));
    };
    let rules = policy.save_rules();
    let saves = scan_saves_for_rules(save_root, rules.as_ref())?;
    let path = provenance_path(game_root, "saves.jsonl");
    let mut recorded = 0usize;
    for save in saves
    {
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "recorded",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": "",
            }),
        )?;
        recorded = recorded.saturating_add(1);
    }
    return Ok(recorded);
}

pub(crate) fn provenance_path(game_root: &Path, name: &str) -> PathBuf
{
    return state_directory(game_root).join("provenance").join(name);
}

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
