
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
    let Some(root) = policy.save_root else {
        return Ok(());
    };
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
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

fn journal_value(text: &str, prefix: &str) -> Option<String>
{
    return text
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .map(unescape_value);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
    include!("sections/part_30.rs");
    include!("sections/part_31.rs");
    include!("sections/part_32.rs");
    include!("sections/part_33.rs");
    include!("sections/part_34.rs");
    include!("sections/part_35.rs");
    include!("sections/part_36.rs");
    include!("sections/part_37.rs");
}
