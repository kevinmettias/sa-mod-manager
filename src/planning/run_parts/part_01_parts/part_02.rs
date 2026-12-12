
/// Materialize the profile into a journaled run. Every step that can fail once
/// copying has begun rolls the run back, so an error never leaves the game
/// folder modded without a cleaned-up journal; `overrides` (preflight blockers
/// forced through) are recorded with the header, before anything is copied.
fn materialize_profile_for_run_inner(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    overrides: &[String],
) -> Result<PathBuf, AppError>
{
    let activate = activate.is_active();
    ensure_gta_install(game_root)?;
    ensure_state(game_root)?;
    // A crashed permanent install leaves a half-applied folder and its lock.
    // A run over it would back up half-installed files as originals, and
    // recovering the install would then conflict with the run.
    if let Some(interrupted) = super::install_lock::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted and is not yet recovered; run `recover --game {}` before starting a run",
            interrupted.txid,
            game_root.display()
        )));
    }
    let profile = read_enabled_profile(game_root, profile_name)?;
    let run_state = create_run_state(game_root, profile_name)?;
    let mut journal = create_claimed_journal(&run_state.journal_path)?;
    write_run_journal_header(&mut journal, RunJournalHeader { txid: &run_state.txid, profile_name })?;
    for reason in overrides
    {
        writeln!(journal, "preflight_override={}", escape_value(reason))?;
    }
    // Record what this profile contained so a later run can be diffed against it.
    match profile_manifest_hash(game_root, profile_name)
    {
        Ok(hash) => writeln!(journal, "profile_manifest_hash={}", escape_value(&hash))?,
        Err(err) => log_warn!("could not hash profile manifest: {err}"),
    }
    // The run is recorded before anything is copied. The deploy history is how
    // gc, and the install, adopt, baseline and state-restore guards, know a run
    // is in the game folder, and a run that dies part way through copying is
    // just as much there. Any failure below rolls the run back, which records
    // that; a run this cannot record is never started.
    if let Err(err) = record_deploy_event(
        game_root,
        "prepared",
        profile_name,
        &run_state.journal_path,
    )
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err.context("record the run in the deploy history"),
        ));
    }

    let skip_files = profile_skip_files(&profile);
    let winners = extract_profile_winners(&profile.extra);
    let winner_provides =
        winner_provided_destinations(&profile.mods, game_root, &winners, &skip_files);
    let winner_rules = WinnerRules {
        claims: &winners,
        provides: &winner_provides,
    };
    let materialize_result = apply_profile_mods_for_run(
        &profile.mods,
        RunPaths { game_root, backup_root: &run_state.backup_root },
        &mut journal,
        RunRules { skip_files: &skip_files, winners: &winner_rules },
    );
    if let Err(err) = materialize_result
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }

    // Profile line patches run after every mod copy, so they edit the file that
    // actually won. The write is journaled like any other materialization.
    let patch_result = apply_profile_patches_for_run(
        &profile.extra,
        game_root,
        &run_state.backup_root,
        &mut journal,
    );
    if let Err(err) = patch_result
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }

    // Reflect the profile's load order into ModLoader's own per-folder priority,
    // so the order the user set actually governs which mod wins at runtime — for
    // sandboxed modloader mods, copy order into distinct folders decides nothing.
    // Journaled like any other write, so an ephemeral run's rollback restores the
    // prior modloader.ini.
    // ModLoader priorities are an SA-specific runtime mechanism; other games use
    // their own load-order/overlay strategies.
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let sa_runtime = adapter
        .map(|adapter| adapter.has_sa_runtime_mechanics())
        .unwrap_or(false);
    if sa_runtime
    {
        let priority_context = ModLoaderPriorityRunContext {
            entries: &profile.mods,
            profile_name,
            game_root,
            backup_root: &run_state.backup_root,
            activate,
        };
        if let Err(err) = write_modloader_priorities_for_run(priority_context, &mut journal)
        {
            return Err(rollback_failed_materialization(
                game_root,
                &run_state.journal_path,
                journal,
                err,
            ));
        }
    }

    if let Err(err) = sync_journal(&mut journal).and_then(|()| after_copy_failpoint())
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }
    if let Err(err) = super::hash_cache::flush_hash_cache(game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    log_info!("prepared ephemeral run: {profile_name}");
    log_info!("journal: {}", run_state.journal_path.display());
    return Ok(run_state.journal_path);
}

fn read_enabled_profile(game_root: &Path, profile_name: &str) -> Result<ProfileJson, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&profile_path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    validate_profile_mods(&profile)?;
    return Ok(profile);
}

/// One profile patch rendered against the file now at `dest`: the bytes to
/// write when it changed anything, in the file's own encoding. A run and an
/// environment build both render through here, so both deploy the same file.
pub(crate) struct RenderedProfilePatch
{
    pub(crate) content: Option<Vec<u8>>,
    pub(crate) applied: usize,
    pub(crate) unmatched: Vec<String>,
}

fn validate_profile_mods(profile: &ProfileJson) -> Result<(), AppError>
{
    let mut ids = BTreeSet::new();
    let mut configs = BTreeSet::new();
    for entry in &profile.mods
    {
        if !ids.insert(entry.id.clone())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` contains duplicate enabled mod id `{}`",
                profile.name, entry.id
            )));
        }
        let config = normalize_path(&entry.config.display().to_string());
        if !configs.insert(config.clone())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` contains duplicate enabled mod config `{config}`",
                profile.name
            )));
        }
        if !entry.config.exists()
        {
            return Err(AppError::Usage(format!(
                "profile `{}` references missing mod config for `{}`: {}",
                profile.name,
                entry.id,
                entry.config.display()
            )));
        }
    }
    return Ok(());
}

fn create_run_state(game_root: &Path, profile_name: &str) -> Result<RunApplyState, AppError>
{
    let ClaimedTransaction {
        txid,
        journal_path,
        backup_root,
    } = claim_transaction(game_root, &format!("run-{}", safe_name(profile_name)))?;
    return Ok(RunApplyState {
        txid,
        journal_path,
        backup_root,
    });
}

fn write_run_journal_header(journal: &mut fs::File, header: RunJournalHeader<'_>) -> Result<(), AppError>
{
    let txid = header.txid;
    let profile_name = header.profile_name;
    writeln!(journal, "version=1")?;
    writeln!(journal, "{DIRECTORIES_JOURNALED}")?;
    writeln!(journal, "txid={}", escape_value(txid))?;
    writeln!(journal, "profile={}", escape_value(profile_name))?;
    writeln!(journal, "mode=ephemeral-run")?;
    writeln!(journal, "created_unix={}", unix_now())?;
    return Ok(());
}

fn apply_profile_mods_for_run(
    entries: &[ProfileModEntry],
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
    } = paths;
    let RunRules {
        skip_files,
        winners,
    } = rules;
    for entry in entries
    {
        write_profile_mod_start(journal, entry)?;
        apply_profile_mod_for_run(
        entry,
        RunPaths { game_root, backup_root },
        journal,
        RunRules { skip_files, winners },
    )?;
    }
    return Ok(());
}

/// Apply the profile's line patches to the materialized files. Patches are
/// adapter-neutral: a target path plus ordered line operations. Encoding is
/// preserved (a UTF-16 config stays UTF-16), unmatched matches are journaled,
/// and the edit goes through the same backup/journal path as a copy so cleanup
/// restores the pre-run file.
fn apply_profile_patches_for_run(
    profile_extra: &BTreeMap<String, serde_json::Value>,
    game_root: &Path,
    backup_root: &Path,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let patches = parse_profile_patches(profile_extra)?;
    for (target, operations) in patches
    {
        let relative = path_from_package_root(&target)?;
        let dest = game_root.join(&relative);
        // A shared profile carries its patches; one aimed at the manager's own
        // records (the active profile, a mod's source or targets) is refused.
        if crate::reporting::is_in_state_directory(&dest, game_root)
        {
            writeln!(
                journal,
                "blocked_state={}|{}",
                escape_value(&target),
                escape_value(&dest.display().to_string())
            )?;
            log_warn!("patch target is the manager's own state, skipped: {target}");
            continue;
        }
        if !dest.is_file()
        {
            writeln!(journal, "patch_missing={}", escape_value(&target))?;
            log_warn!("patch target missing, skipped: {target}");
            continue;
        }
        let rendered = render_profile_patch(&dest, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            writeln!(
                journal,
                "patch_unmatched={}|{}",
                escape_value(&target),
                escape_value(unmatched)
            )?;
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        let mut context = CopyJournalContext {
            game_root,
            backup_root,
            journal,
        };
        apply_generated_bytes_with_journal(&content, &dest, &mut context)?;
        writeln!(
            journal,
            "patch_applied={}|{}",
            escape_value(&target),
            rendered.applied
        )?;
        log_info!("patched {target}: {} line edit(s)", rendered.applied);
    }
    return Ok(());
}

/// The install and backup roots one run copies between.
struct RunPaths<'a>
{
    game_root: &'a Path,
    backup_root: &'a Path,
}

/// The per-run skip and winner rules.
struct RunRules<'a>
{
    skip_files: &'a [String],
    winners: &'a WinnerRules<'a>,
}

pub(crate) fn render_profile_patch(
    dest: &Path,
    target: &str,
    operations: &[LinePatch],
) -> Result<RenderedProfilePatch, AppError>
{
    let bytes = fs::read(dest).with_context(|| format!("read patch target {}", dest.display()))?;
    let decoded = decode_text_with_encoding(&bytes);
    let outcome = apply_line_patches(&decoded.text, operations);
    let content = if outcome.text == decoded.text
    {
        None
    }
    else
    {
        Some(encode_text_strict(&outcome.text, decoded.encoding).map_err(|detail| {
            AppError::Usage(format!("cannot apply profile patch to {target}: {detail}"))
        })?)
    };
    return Ok(RenderedProfilePatch {
        content,
        applied: outcome.applied,
        unmatched: outcome.unmatched,
    });
}

/// For each enabled mod a `winners` rule names, the destinations its run would
/// write ([`winner_destination_key`]s). A winner claim decides only among a
/// destination's providers: `data/*.dat -> b` must not suppress another mod's
/// copy of a file `b` does not have, which no mod would then install. This
/// mirrors what a run copies: a disabled or needs-review mod provides nothing,
/// and bootstrap roots, runtime-layer and save files, and `skip_files` are
/// left out. A winner whose files cannot be listed without extracting an
/// archive (or whose config cannot be read) is [`WinnerFiles::Unlisted`], so
/// its claims apply as written. `entries` are the mods the run deploys; a
/// winner not among them is absent and provides nothing.
pub(crate) fn winner_provided_destinations(
    entries: &[ProfileModEntry],
    game_root: &Path,
    winners: &BTreeMap<String, String>,
    skip_files: &[String],
) -> WinnerProvides
{
    let named: BTreeSet<String> = winners.values().map(|id| id.to_lowercase()).collect();
    let mut provided = BTreeMap::new();
    for entry in entries
    {
        let id = entry.id.to_lowercase();
        if !named.contains(&id)
        {
            continue;
        }
        let Ok(config) = read_mod_config_json(&entry.config) else {
            provided.insert(id, WinnerFiles::Unlisted);
            continue;
        };
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !entry.enabled || !config.enabled || config.review.as_deref() == Some("needs-review")
        {
            provided.insert(id, WinnerFiles::Known(BTreeSet::new()));
            continue;
        }
        let source_root = match &config.source_root
        {
            Some(root) => root.clone(),
            None if config.package.is_dir() => config.package.clone(),
            None => {
                provided.insert(id, WinnerFiles::Unlisted);
                continue;
            }
        };
        let mut destinations = BTreeSet::new();
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if root.kind.eq_ignore_ascii_case("bootstrap")
            {
                continue;
            }
            let root_winner_destinations_value = root_winner_destinations(
                &root,
                WinnerRootScan {
                    source_root: &source_root,
                    game_root,
                    skip_files,
                },
            );
            destinations.extend(root_winner_destinations_value);
        }
        provided.insert(id, WinnerFiles::Known(destinations));
    }
    return provided;
}

/// The source and rules a winner-claim root scan reads.
struct WinnerRootScan<'a>
{
    source_root: &'a Path,
    game_root: &'a Path,
    skip_files: &'a [String],
}
