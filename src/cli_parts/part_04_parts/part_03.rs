
fn handle_preflight_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut force = false;
    let mut json = false;
    let mut verify_tree = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--json" => json = true,
            "--verify" => verify_tree = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("preflight takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let outcome = preflight_profile_verified(&game_root, &profile, ForceMode::from_force(force), if verify_tree { HashDepth::Full } else { HashDepth::Quick })?;
    if json
    {
        let document = serde_json::json!({
            "profile": profile,
            "blockers": outcome.blockers,
            "warnings": outcome.warnings,
            "overrides": outcome.overrides,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preflight: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("preflight: {profile}");
        if outcome.blockers.is_empty()
        {
            println!("blockers: none");
        }
        else
        {
            println!("blockers:");
            for blocker in &outcome.blockers
            {
                println!("  - {blocker}");
            }
        }
        if !outcome.warnings.is_empty()
        {
            println!("warnings:");
            for warning in &outcome.warnings
            {
                println!("  - {warning}");
            }
        }
        if !outcome.overrides.is_empty()
        {
            println!("overrides (--force):");
            for line in &outcome.overrides
            {
                println!("  - {line}");
            }
        }
    }
    if outcome.is_blocked()
    {
        return Err(AppError::Usage(outcome.blocker_message()));
    }
    return Ok(());
}

fn handle_profile_for_save_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if save.is_some()
                {
                    return Err(usage_error("profile-for-save takes one save name or path"));
                }
                save = Some(other.to_string());
            }
        }
    }
    let save = save.ok_or_else(|| usage_error("profile-for-save needs a save name or path"))?;
    let record = profile_for_save(&game_root, &save);
    if json
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save profile: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return match record
    {
        Some(record) => print_save_profile_record(&record),
        None => {
            println!("no recorded run produced save `{save}`");
            println!("Try `reconstruct --save <path> --mod-roots <folders>` for timestamp inference.");
            Ok(())
        }
    };
}

/// Print a recorded save profile as a human-readable block.
fn print_save_profile_record(record: &SaveProfileRecord) -> Result<(), AppError>
{
    println!("save    : {}", record.save);
    println!("profile : {}", record.profile);
    if !record.journal.is_empty()
    {
        println!("journal : {}", record.journal);
    }
    if let Some(snapshot) = &record.snapshot
    {
        println!("snapshot: {snapshot}");
    }
    if record.mtime_unix > 0
    {
        println!("mtime   : {}", human_datetime(record.mtime_unix));
    }
    return Ok(());
}

/// List the manager trash batches, as JSON or a human list.
fn print_trash_list(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let batches = list_trash(game_root)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&batches)
            .map_err(|err| AppError::Tool(format!("serialize trash: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if batches.is_empty()
    {
        println!("trash is empty");
    }
    for batch in batches
    {
        println!(
            "{}  {}  {} file(s)  {}",
            batch.name,
            human_datetime(batch.created_unix),
            batch.entries.len(),
            human_bytes(batch.bytes)
        );
        for entry in &batch.entries
        {
            println!("  {}", entry.original);
        }
    }
    return Ok(());
}

/// Restore one batch, refusing before moving anything if a destination exists
/// and the user did not ask to replace it.
fn restore_trash_command(
    game_root: &Path,
    batch: Option<String>,
    force: ForceMode,
) -> Result<(), AppError>
{
    let batch = batch.ok_or_else(|| usage_error("trash restore needs a batch name"))?;
    let _lock = acquire_run_lock(game_root)?;
    let restored = restore_trash(game_root, &batch, force)?;
    println!("restored {restored} item(s) from {batch}");
    return Ok(());
}

fn empty_trash_command(
    game_root: &Path,
    days: Option<u64>,
    confirmed: Confirmation,
) -> Result<(), AppError>
{
    if !confirmed.is_confirmed()
    {
        return Err(usage_error("trash empty is permanent; re-run with --yes"));
    }
    // Emptying the trash takes the run lock itself.
    let (batches, bytes) = empty_trash(game_root, days)?;
    println!("emptied {batches} batch(es), freed {}", human_bytes(bytes));
    return Ok(());
}

fn handle_reconstruct_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
    let mut roots = Vec::new();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--save" => {
                save = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save requires a save name or path"))?,
                );
            }
            "--mod-roots" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--mod-roots requires a path-separated list"))?;
                roots.extend(env::split_paths(&value));
            }
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let save = save.ok_or_else(|| usage_error("reconstruct needs --save <name-or-path>"))?;
    if roots.is_empty()
    {
        roots = default_mod_roots();
    }
    if roots.is_empty()
    {
        return Err(usage_error(
            "no mod roots; pass --mod-roots <a;b> or set mod_roots in the config",
        ));
    }
    let reconstruction = reconstruct_save(&game_root, &save, &roots)?;
    if json
    {
        let text = serde_json::to_string_pretty(&reconstruction)
            .map_err(|err| AppError::Tool(format!("serialize reconstruction: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("save : {}", reconstruction.save);
    println!("mtime: {}", human_datetime(reconstruction.save_mtime_unix));
    match &reconstruction.known_profile
    {
        Some(record) => println!("recorded profile: {} ({})", record.profile, record.journal),
        None => println!("recorded profile: none"),
    }
    println!();
    println!("Archives modified at or before the save, closest first.");
    println!("This is timestamp inference, not a record of what the save saw.");
    if reconstruction.candidates.is_empty()
    {
        println!("  (no candidate archives under the given roots)");
    }
    for candidate in &reconstruction.candidates
    {
        println!(
            "  {:<6} {}  ({} before save)",
            candidate.confidence,
            candidate.archive,
            human_bytes(candidate.delta_seconds)
        );
    }
    return Ok(());
}

fn handle_modloader_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "prune".to_string());
    let mut dry_run = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if subcommand != "prune"
    {
        return Err(usage_error(&format!(
            "unknown modloader subcommand `{subcommand}`; expected prune"
        )));
    }
    // Held before modloader.ini is read, so a run cannot deploy its own copy
    // between this read and the rewrite; a dry run writes nothing.
    let run_lock = if dry_run
    {
        None
    }
    else
    {
        Some(acquire_run_lock(&game_root)?)
    };
    let prune = prune_stale_managed_profiles(&game_root)?;
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        println!("modloader.ini has no stale managed profiles");
        return Ok(());
    }
    for profile in &prune.removed_profiles
    {
        println!("remove stale section: {profile}");
    }
    if prune.reset_active_profile
    {
        println!("reset [Folder.Config] Profile to Default (managed profile no longer exists)");
    }
    let Some(run_lock) = run_lock
    else
    {
        println!("dry run: modloader.ini not changed");
        return Ok(());
    };
    let content = prune
        .rendered
        .ok_or_else(|| AppError::Tool("prune produced no content".to_string()))?;
    let ini = game_root.join("modloader").join("modloader.ini");
    let journal = rewrite_game_file_journaled(
        &run_lock,
        GameFileRewrite {
            game_root: &game_root,
            path: &ini,
            content: &content,
            description: "modloader-prune",
        },
    )?;
    println!("rewrote: {}", ini.display());
    println!("journal: {}", journal.display());
    println!("restore with: cleanup-run {}", journal.display());
    return Ok(());
}

fn handle_baseline_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "diff".to_string());
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    return match subcommand.as_str()
    {
        "create" => {
            let (path, count) = create_baseline(&game_root)?;
            println!("baseline: {} ({count} file(s))", path.display());
            Ok(())
        }
        "diff" => print_baseline_diff(&game_root, OutputMode::from_json(json)),

        other => Err(usage_error(&format!(
            "unknown baseline subcommand `{other}`; expected create or diff"
        ))),
    };
}

/// Print the current baseline difference, as JSON or a human list.
fn print_baseline_diff(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{

    let Some(diff) = diff_baseline(game_root)? else {
        println!("no baseline yet; run `baseline create`");
        return Ok(());
    };
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&diff)
            .map_err(|err| AppError::Tool(format!("serialize baseline diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "baseline {} file(s), {} unchanged, {} changed, {} missing",
        diff.baseline_files,
        diff.unchanged,
        diff.changed.len(),
        diff.missing.len()
    );
    for path in &diff.changed
    {
        println!("  changed {path}");
    }
    for path in &diff.missing
    {
        println!("  missing {path}");
    }
    return Ok(());

}

#[cfg(test)]
mod modloader_prune_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn modloader_prune_waits_for_a_live_run()
    {
        // A managed launch holds the run lock while the game runs, so nothing
        // else rewrites the files the run deployed. `modloader prune` rewrote
        // modloader.ini without taking it; when the game closed, the run's
        // rollback found modloader.ini changed under it, refused to restore
        // anything, and left the game folder modded.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-modloader-prune-locked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let ini = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        let original = "[Folder.Config]\nProfile = Default\n[Profiles.SAMM_gone.Priority]\nA = 1\n";
        fs::write(&ini, original).fixture("write fixture");
        let arguments = vec![
            "prune".to_string(),
            GAME_FLAG.to_string(),
            root.display().to_string(),
        ];

        let live_run = acquire_run_lock(&root).fixture("a run is live");
        let refused = handle_modloader_command(arguments.clone());
        assert!(refused.is_err(), "prune waits for the live run");
        assert_eq!(fs::read_to_string(&ini).fixture("read ini"), original, "modloader.ini is untouched");
        drop(live_run);

        handle_modloader_command(arguments).fixture("prune once the run ends");
        assert!(!fs::read_to_string(&ini).fixture("read ini").contains("SAMM_gone"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
