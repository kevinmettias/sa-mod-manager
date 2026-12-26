//! Recording the saves a run wrote, read from its journal after the game exits.

use crate::workspace::saves_reconstruction::{append_jsonl, provenance_path};
use super::{Path, AppError, read_capped, MAX_CONTROL_FILE_BYTES, resolve_save_policy, SavePolicyOverrides, scan_saves_for_rules, fs, json_escape, unescape_value};

/// Record the saves whose mtimes fall inside a run, once per save+mtime. Called
/// after the game exits, before rollback.
pub(crate) fn observe_saves_for_journal(
    game_root: &Path,
    journal: &Path,
) -> Result<(), AppError>
{
    let text = read_capped(journal, MAX_CONTROL_FILE_BYTES).ok();
    let Some(text) = text else {
        return Ok(());
    };
    let profile = journal_value(&text, "profile=").unwrap_or_else(|| "unknown".to_string());
    let started = journal_value(&text, "created_unix=")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let policy = resolve_save_policy(game_root, &profile, &SavePolicyOverrides::default());
    let rules = policy.save_rules();
    let Some(root) = policy.save_root.folder()? else {
        return Ok(());
    };
    let saves = scan_saves_for_rules(root, rules.as_ref())?;
    let path = provenance_path(game_root, "saves.jsonl");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    for save in saves
    {
        if save.mtime_unix < started
        {
            continue;
        }
        let key = format!("\"save\":\"{}\"", json_escape(&save.name));
        let marker = format!("\"mtime_unix\":{}", save.mtime_unix);
        if existing.contains(&key) && existing.contains(&marker)
        {
            continue;
        }
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "observed",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": journal.display().to_string(),
            }),
        )?;
    }
    return Ok(());
}

pub(super) fn journal_value(text: &str, prefix: &str) -> Option<String>
{
    return text
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .map(unescape_value);
}
