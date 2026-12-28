//! Findings about the imported-mod library: changed sources, orphaned folders and unreadable state files.

use super::{Path, Finding, state_directory, fs, BTreeSet, read_mod_config_json, HashDepth, FindingDraft, Severity, EVIDENCE_LIMIT, OsStr, read_profile_json};

/// Report imported mods whose library source no longer matches its import
/// manifest (deleted/edited files would otherwise materialize silently).
pub(super) fn collect_library_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    // Without the folder no mod was ever added, but a first import that failed
    // may still have left its files in the library.
    let mods_root = state_directory(game_root).join("mods");
    let entries = fs::read_dir(&mods_root).into_iter().flatten();
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    let mut unreadable: Vec<String> = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if let Some(name) = entry.file_name().to_str()
        {
            referenced.insert(name.to_string());
        }
        let config_path = entry.path().join("mod.json");
        let config = match read_mod_config_json(&config_path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                if config_path.is_file()
                {
                    unreadable.push(format!("mods/{}/mod.json: {err}", entry.file_name().to_string_lossy()));
                }
                continue;
            }
        };
        let Ok(Some(drift)) = super::super::integrity::verify_library(game_root, &config, HashDepth::Quick) else {
            continue;
        };
        if drift.is_drifted()
        {
            // A source gone with no import record has nothing to mismatch.
            let problem = if drift.source_missing { "are gone" } else { "changed since the import" };
            FindingDraft::new(
                "library",
                &format!("library.{}.drift", drift.mod_id),
                Severity::Warning,
                &format!("The files of {} in the library {problem}", drift.mod_id),
            )
            .detail(drift.summary())
            .fix("Import the mod again, or bring its files back: \"Trash\" on the Health page, or `trash list`.")
            .push(findings);
        }
    }
    report_unreferenced_library_folders(game_root, &referenced, findings);
    report_unreadable_state_files(game_root, unreadable, findings);
}

/// A failed import can leave `library/<id>` with no `import.json` and no mod
/// config (the real GTA V encrypted-package attempt did). Nothing can deploy
/// it and no command lists it, so doctor names it for cleanup.
pub(super) fn report_unreferenced_library_folders(
    game_root: &Path,
    referenced: &BTreeSet<String>,
    findings: &mut Vec<Finding>,
)
{
    let library_root = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library_root) else {
        return;
    };
    let mut incomplete: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            !referenced.contains(&name) && !entry.path().join("import.json").is_file()
        })
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    if incomplete.is_empty()
    {
        return;
    }
    incomplete.sort();
    FindingDraft::new(
        "library",
        "library.unreferenced",
        Severity::Info,
        &match incomplete.as_slice()
        {
            [only] => format!("The library has no record of its folder {only}"),
            several => format!("The library has no record of {} of its folders", several.len()),
        },
    )
    .detail("An import that failed can leave files behind, and no profile uses them. Import the mod again to use it, or remove the folder.")
    .evidence(incomplete.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}

/// Name the profiles and mod configs that do not parse (`unreadable` holds
/// the mod configs the library pass found). Each breaks every command that
/// reads it, and doctor's own passes skipped them without a word.
pub(super) fn report_unreadable_state_files(game_root: &Path, mut unreadable: Vec<String>, findings: &mut Vec<Finding>)
{
    if let Ok(entries) = fs::read_dir(state_directory(game_root).join("profiles"))
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            let is_profile = path.is_file()
                && path
                    .extension()
                    .and_then(OsStr::to_str)
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
            if !is_profile
            {
                continue;
            }
            if let Err(err) = read_profile_json(&path)
            {
                unreadable.push(format!("profiles/{}: {err}", entry.file_name().to_string_lossy()));
            }
        }
    }
    if unreadable.is_empty()
    {
        return;
    }
    unreadable.sort();
    FindingDraft::new(
        "state",
        "state.unreadable",
        Severity::Warning,
        &if unreadable.len() == 1 { "A profile or mod file cannot be read".to_string() } else { format!("{} profile or mod files cannot be read", unreadable.len()) },
    )
    .detail("Whatever reads such a file fails until it is whole again.")
    .fix("Bring back an earlier copy (`backup list`, `trash list`), or repair the JSON by hand.")
    .evidence(unreadable.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}
