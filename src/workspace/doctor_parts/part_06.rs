
/// Print the last run with the two log tails, without requiring the full doctor.
pub(crate) fn print_last_run(game_root: &Path) -> Result<(), AppError>
{
    let report = collect_doctor_report(game_root)?;
    if let Some(root) = &report.environment_root
    {
        println!("environment: {root}");
    }
    if let Some(session) = &report.latest_session
    {
        println!(
            "latest environment session: {} state={} exit={:?} started={} updated={}",
            session.session_id,
            session.state,
            session.game.exit_code,
            human_datetime(session.started_unix),
            human_datetime(session.updated_unix)
        );
        println!(
            "session profile: {} save set: {} backend: {}",
            session.profile, session.save_set, session.backend
        );
        for note in &session.notes
        {
            println!("  note: {note}");
        }
    }
    else
    {
        println!("latest environment session: none");
    }
    let session_is_current = is_environment_session_newer(&report);
    if let Some(journal) = &report.latest_journal
    {
        if session_is_current
        {
            println!("latest journal (older than the environment session): {journal}");
        }
        else
        {
            println!("latest journal: {journal}");
        }
    }
    else
    {
        println!("latest journal: none");
    }
    match &report.last_run
    {
        Some(outcome) => println!(
            "last journaled run: {} exit={:?} duration={:?}ms",
            outcome.result, outcome.exit_code, outcome.duration_ms
        ),
        None => println!("last journaled run: none"),
    }
    if !session_is_current
        && let Some(outcome) = &report.last_run
        && outcome.result != RUN_RESULT_SUCCESS
    {
        println!("failed run profile: {}", outcome.profile);
        if let Some(journal) = &report.latest_journal
        {
            print_journal_mods(journal);
        }
    }
    // Log tails differ by runtime; an environment profile writes them in its
    // own tree, not the untouched install.
    let runtime_root = report
        .environment_root
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| game_root.to_path_buf());
    let adapter = discover_install_at(&runtime_root).map(|install| install.adapter);
    let log_files = adapter
        .map(|adapter| adapter.runtime_log_files())
        .unwrap_or(GameAdapterId::GtaSa.runtime_log_files());
    for log in log_files
    {
        let path = runtime_root.join(log.path);
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or(log.path);
        print_tail(&path, name, log.lines);
    }
    for name in ["CrashInfo.log", "crashinfo.log"]
    {
        let path = runtime_root.join(name);
        if path.is_file()
        {
            print_tail(&path, name, LOG_TAIL_LINES);
            break;
        }
    }
    return Ok(());
}

/// The mods a run applied, read from its journal, so a failed launch can be
/// narrowed to the profile it ran under.
fn print_journal_mods(journal: &str)
{
    let Ok(text) = fs::read_to_string(journal) else {
        return;
    };
    let mut mods: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix("profile_mod="))
        .filter_map(|value| value.split('|').next())
        .map(ToString::to_string)
        .collect();
    mods.sort();
    mods.dedup();
    if !mods.is_empty()
    {
        println!("mods in run: {}", mods.join(", "));
    }
}

/// ModLoader folders present in the game but not referenced by any manager mod.
fn collect_unmanaged_modloader_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let modloader = runtime_root.join("modloader");
    let Ok(entries) = fs::read_dir(&modloader) else {
        return;
    };
    let mut owned: BTreeSet<String> = BTreeSet::new();
    // The active profile's identity-root overrides own live folders even when
    // the mod config's own roots point elsewhere (F43's per-profile model).
    let profile_overrides = active_profile_root_overrides(game_root);
    // Imported mods by id/name with the targets their roots use. A live folder
    // that names one of them but is not owned by a `modloader/` root is a
    // different case from a folder nothing knows about.
    let mut imported: Vec<(String, String, Vec<String>)> = Vec::new();
    if let Ok(mods) = fs::read_dir(state_directory(game_root).join("mods"))
    {
        for entry in mods.filter_map(|entry| entry.ok())
        {
            let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else {
                continue;
            };
            let overrides = profile_overrides.get(&config.id.to_ascii_lowercase());
            let mut targets = Vec::new();
            for root in &config.install_roots
            {
                let target = overrides
                    .and_then(|overrides| overrides.get(&root.source))
                    .cloned()
                    .unwrap_or_else(|| root.target.clone());
                record_modloader_target(&target, &mut targets, &mut owned);
            }
            let haystack = super::load_order::normalize_match_text(&format!(
                "{} {}",
                config.id,
                config.name.as_deref().unwrap_or("")
            ));
            imported.push((config.id.clone(), haystack, targets));
        }
    }
    let installed = installed_modloader_folders(game_root, &modloader);
    owned.extend(installed);
    let mut unmanaged = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_')
        {
            continue;
        }
        if !owned.contains(&name.to_ascii_lowercase())
        {
            unmanaged.push(name);
        }
    }
    if unmanaged.is_empty()
    {
        return;
    }
    unmanaged.sort();
    let mut unmatched = Vec::new();
    for name in unmanaged
    {
        let key = super::load_order::normalize_match_text(&name);
        let matched = imported.iter().find(|(id, haystack, _)| {
            super::load_order::normalize_match_text(id) == key || haystack.contains(&key)
        });
        let Some((id, _, targets)) = matched else {
            unmatched.push(name);
            continue;
        };
        let target_list = if targets.is_empty() {
            "(none)".to_string()
        } else {
            targets.join(", ")
        };
        FindingDraft::new(
            "modloader",
            "modloader.unmanaged_matched_folder",
            Severity::Info,
            &format!("ModLoader folder `{name}` is not managed but matches imported mod `{id}`"),
        )
        .detail(format!(
            "That mod's install roots target {target_list}; `adopt --merge --apply --profile <active>` adds a per-profile identity root so this live folder is represented."
        ))
        .evidence(vec![name])
        .fix("Run `adopt --merge --apply --profile <active>` to model this live folder as a profile identity root.")
        .push(findings);
    }
    if unmatched.is_empty()
    {
        return;
    }
    let profile = read_active_profile(game_root);
    FindingDraft::new(
        "modloader",
        "modloader.unmanaged_folders",
        Severity::Info,
        &format!("{} ModLoader folder(s) are not managed", unmatched.len()),
    )
    .detail("They load normally but the manager cannot disable or reorder them.")
    .evidence(unmatched.iter().take(EVIDENCE_LIMIT_LONG).cloned().collect())
    .fix(format!(
        "Run `adopt --merge --apply --profile {profile}` to model them in this profile without copying files."
    ))
    .push(findings);
}

/// The active profile's enabled root-target overrides, keyed by lowercase mod
/// id and then by install-root source.
fn active_profile_root_overrides(game_root: &Path) -> BTreeMap<String, BTreeMap<String, String>>
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return BTreeMap::new();
    };
    let mut overrides: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let targets: BTreeMap<String, String> = entry
            .root_overrides
            .iter()
            .filter_map(|(source, root_override)| {
                root_override
                    .target
                    .clone()
                    .map(|target| (source.clone(), target))
            })
            .collect();
        if !targets.is_empty()
        {
            overrides.insert(entry.id.to_ascii_lowercase(), targets);
        }
    }
    return overrides;
}

/// Imported mods whose source contains one of the named bootstrap files. A
/// loader that exists in the library but not in the game needs enabling, not
/// another download.
fn library_bootstrap_providers(game_root: &Path, names: &[&str]) -> Vec<(String, String)>
{
    let wanted: BTreeSet<String> = names
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let mut providers = Vec::new();
    let Ok(mods) = fs::read_dir(state_directory(game_root).join("mods")) else {
        return providers;
    };
    for entry in mods.filter_map(|entry| entry.ok())
    {
        let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else {
            continue;
        };
        let source = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        let files = if source.is_file() {
            vec![source]
        } else if source.is_dir() {
            collect_files_recursive(&source).unwrap_or_default()
        } else {
            Vec::new()
        };
        for file in files
        {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if wanted.contains(&name)
            {
                providers.push((config.id.clone(), name));
                break;
            }
        }
    }
    providers.sort();
    providers.dedup();
    return providers;
}

/// How to install a file an imported mod provides: a runtime-layer file (a
/// proxy loader) is never copied by a run, so it needs `bootstrap-install`;
/// ordinary content is materialized by a run — with no "enable it" advice when
/// the mod is already enabled in the active profile.
fn provider_hint(game_root: &Path, providers: &[(String, String)]) -> String
{
    let enabled = enabled_mod_ids_for_active_profile(game_root);
    let listing = |items: &[&(String, String)]| -> String {
        items
            .iter()
            .map(|(id, file)| format!("`{file}` is in imported mod `{id}`"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut runtime: Vec<&(String, String)> = Vec::new();
    let mut enabled_content: Vec<&(String, String)> = Vec::new();
    let mut disabled_content: Vec<&(String, String)> = Vec::new();
    for provider in providers.iter().take(PROVIDER_SAMPLE_LIMIT)
    {
        if is_runtime_layer_file(Path::new(&provider.1))
        {
            runtime.push(provider);
        }
        else if enabled.contains(&provider.0.to_ascii_lowercase())
        {
            enabled_content.push(provider);
        }
        else
        {
            disabled_content.push(provider);
        }
    }
    let mut hints = Vec::new();
    if !enabled_content.is_empty()
    {
        hints.push(format!(
            "{}; it is already enabled in the profile, so run prepare-run to materialize it",
            listing(&enabled_content)
        ));
    }
    if !disabled_content.is_empty()
    {
        hints.push(format!(
            "{}; enable it in the profile and run prepare-run",
            listing(&disabled_content)
        ));
    }
    if !runtime.is_empty()
    {
        hints.push(format!(
            "{}; install it once with `bootstrap-install {}` (runs never copy runtime files)",
            listing(&runtime),
            runtime[0].0
        ));
    }
    return format!("{}.", hints.join(". "));
}

/// The enabled mod ids of the active profile, lowercased for comparison.
fn enabled_mod_ids_for_active_profile(game_root: &Path) -> BTreeSet<String>
{
    let profile = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let Ok(profile) = read_profile_json(&path) else
    {
        return BTreeSet::new();
    };
    return profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| entry.id.to_ascii_lowercase())
        .collect();
}

/// Stale `[Profiles.SAMM_*]` sections for profiles that no longer exist.
fn collect_modloader_stale_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(prune) = super::modloader_cleanup::prune_stale_managed_profiles(game_root) else {
        return;
    };
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        return;
    }
    let mut evidence = prune.removed_profiles.clone();
    if prune.reset_active_profile
    {
        evidence.push("[Folder.Config] Profile points at a missing managed profile".to_string());
    }
    FindingDraft::new(
        "modloader",
        "modloader.stale_managed_profiles",
        Severity::Info,
        "modloader.ini contains stale managed profile sections",
    )
    .detail("These sections belong to profiles the manager no longer has; they are safe to prune.")
    .evidence(evidence)
    .fix("Run `modloader prune` to remove them through a journaled edit.")
    .push(findings);
}

/// Report vanilla game files that no longer match the user's baseline.
fn collect_baseline_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(Some(diff)) = super::baseline::diff_baseline(game_root) else {
        return;
    };
    if diff.is_clean()
    {
        return;
    }
    let mut evidence: Vec<String> = diff.changed.iter().take(CHANGED_SAMPLE_LIMIT).cloned().collect();
    evidence.extend(diff.missing.iter().take(CHANGED_SAMPLE_LIMIT).cloned());
    FindingDraft::new(
        "baseline",
        "baseline.drift",
        Severity::Warning,
        &format!(
            "{} game file(s) differ from the baseline, {} missing",
            diff.changed.len(),
            diff.missing.len()
        ),
    )
    .detail("The baseline captures the vanilla executable, data/config, IMG and GXT files.")
    .evidence(evidence)
    .fix("Review the changes; if intentional, run `baseline create` to accept them.")
    .push(findings);
}

/// Report imported mods whose library source no longer matches its import
/// manifest (deleted/edited files would otherwise materialize silently).
fn collect_library_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return;
    };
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
        let Ok(Some(drift)) = super::integrity::verify_library(game_root, &config, HashDepth::Quick) else {
            continue;
        };
        if drift.is_drifted()
        {
            // A source gone with no import record has nothing to mismatch.
            let problem = if drift.source_missing { "source is missing" } else { "no longer matches import.json" };
            FindingDraft::new(
                "library",
                &format!("library.{}.drift", drift.mod_id),
                Severity::Warning,
                &format!("{} library {problem}", drift.mod_id),
            )
            .detail(drift.summary())
            .fix("Re-import the package, or restore the library from trash.")
            .push(findings);
        }
    }
    report_unreferenced_library_folders(game_root, &referenced, findings);
    report_unreadable_state_files(game_root, unreadable, findings);
}
