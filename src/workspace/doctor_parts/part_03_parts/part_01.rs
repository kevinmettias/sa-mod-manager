/// Incomplete or unreadable control-state snapshots. A corrupt snapshot is not
/// automatically deleted; the finding names the id so the user can inspect the
/// evidence or choose another snapshot.
fn collect_state_backup_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(backups) = super::state_backup::list_state_backups(
        super::state_backup::StateBackupTarget::Game(game_root),
    ) else {
        return;
    };
    for backup in backups
        .into_iter()
        .filter(|backup| backup.in_progress || backup.error.is_some())
        .take(EVIDENCE_LIMIT)
    {
        let detail = backup
            .error
            .clone()
            .unwrap_or_else(|| "the snapshot did not finish writing".to_string());
        findings.push(Finding {
            id: "state-backup-incomplete".to_string(),
            severity: Severity::Warning,
            category: "backup".to_string(),
            title: "A control-state snapshot is incomplete".to_string(),
            detail: format!(
                "state backup `{}` is not restorable: {detail}",
                backup.id
            ),
            evidence: vec![backup.id.clone()],
            suppressed: false,
            suggested_fix: Some(
                "Choose another snapshot with `backup list`, or create a fresh one with `backup create`"
                    .to_string(),
            ),
        });
    }
}

/// Runtime-layer files the active profile expects but the game folder does not
/// have. A run never copies these, so the finding names the file and provider
/// and points at the reversible install command.
fn collect_runtime_layer_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let profile = read_active_profile(game_root);
    let Ok(plan) = collect_bootstrap_plan(game_root, &profile) else
    {
        return;
    };
    // Do not repeat a file another finding already names (an adapter's
    // "ScriptHookV.dll is missing" is the same fact). Report only files no
    // existing finding covers.
    let mut uncovered = Vec::new();
    for file in plan.files.iter().filter(|file| {
        !file.exists && !runtime_root.join(&file.destination).exists()
    })
    {
        let name = file
            .destination
            .rsplit('/')
            .next()
            .unwrap_or(&file.destination)
            .to_ascii_lowercase();
        let covered = findings.iter().any(|finding| {
            finding.title.to_ascii_lowercase().contains(&name)
                || finding.detail.to_ascii_lowercase().contains(&name)
                || finding
                    .evidence
                    .iter()
                    .any(|evidence| evidence.to_ascii_lowercase().contains(&name))
        });
        if !covered
        {
            uncovered.push(format!("{} from {}", file.destination, file.mod_id));
        }
    }
    if uncovered.is_empty()
    {
        return;
    }
    let missing_count = uncovered.len();
    findings.push(Finding {
        id: "runtime-layer-missing".to_string(),
        severity: Severity::Warning,
        category: "runtime".to_string(),
        title: "Runtime layer files are missing".to_string(),
        detail: format!(
            "{missing_count} runtime file(s) the profile `{profile}` expects are not in the game folder; runs never copy them."
        ),
        evidence: uncovered.into_iter().take(EVIDENCE_LIMIT).collect(),
        suppressed: false,
        suggested_fix: Some(
            "Run `bootstrap-plan <profile>` then `bootstrap-install <mod-id>` for one provider".to_string(),
        ),
    });
}

/// Findings that come from the tools around the game rather than its files:
/// Steam's own install state and Special K's blacklist. Both sources are
/// read-only and authoritative; the manager only reports them.
fn collect_environment_integration_findings(
    game_root: &Path,
    special_k_root: Option<&Path>,
    findings: &mut Vec<Finding>,
)
{
    let steam = collect_steam_status(&[(String::from("doctor"), game_root.to_path_buf())]);
    if let Some(status) = steam.first()
    {
        push_steam_finding(status, findings);
    }
    let Some(root) = special_k_root else
    {
        return;
    };
    let instances = steam_instance_names(&steam);
    let Ok(special_k) = collect_special_k_status(root, &instances) else
    {
        return;
    };
    push_special_k_finding(&special_k, findings);
}

fn push_steam_finding(
    status: &super::steam::SteamGameStatus,
    findings: &mut Vec<Finding>,
)
{
    let Some(library) = &status.library else
    {
        return;
    };
    let Some(app_id) = &status.app_id else
    {
        findings.push(Finding {
            id: "steam-manifest-missing".to_string(),
            severity: Severity::Info,
            category: "steam".to_string(),
            title: "Inside a Steam library without an app manifest".to_string(),
            detail: format!(
                "{} is under {library} but no appmanifest_<id>.acf names its common folder; Steam may not manage this install.",
                status.root
            ),
            evidence: vec![library.clone(), status.root.clone()],
            suppressed: false,
            suggested_fix: None,
        });
        return;
    };
    let Some(flags) = status.state_flags else
    {
        return;
    };
    if flags & STEAM_STATE_UPDATE_REQUIRED != 0
    {
        return;
    }
    findings.push(Finding {
        id: "steam-app-not-installed".to_string(),
        severity: Severity::Warning,
        category: "steam".to_string(),
        title: "Steam reports this app is not fully installed".to_string(),
        detail: format!(
            "Steam app {app_id} has StateFlags {flags}; update or verify it in Steam before playing a modded profile."
        ),
        evidence: vec![
            library.clone(),
            status.name.clone().unwrap_or_default(),
            status.root.clone(),
        ],
        suppressed: false,
        suggested_fix: Some("Update or verify the game in Steam".to_string()),
    });
}

fn push_special_k_finding(status: &super::special_k::SpecialKStatus, findings: &mut Vec<Finding>)
{
    if let Some(instance) = status
        .instances
        .iter()
        .find(|instance| !instance.blacklist_matches.is_empty())
    {
        findings.push(Finding {
            id: "special-k-blacklisted".to_string(),
            severity: Severity::Info,
            category: "special-k".to_string(),
            title: "Special K blacklists this game".to_string(),
            detail: format!(
                "Special K at {} will not inject into {}; the blacklist names {}.",
                status.root,
                instance.root,
                instance.blacklist_matches.join(", ")
            ),
            evidence: instance.blacklist_matches.clone(),
            suppressed: false,
            suggested_fix: None,
        });
    }
    // The dangerous case is the one the old check never reported: a game SK
    // does not blacklist is injected whenever its global service is running.
    // A recorded crash log turns that from a possibility into evidence.
    let Some(injected) = status.instances.iter().find(|instance| {
        instance.blacklist_matches.is_empty() && instance.profile.is_some()
    })
    else
    {
        return;
    };
    let profile = injected.profile.as_deref().unwrap_or_default();
    if let Some(crash_log) = &injected.crash_log
    {
        findings.push(Finding {
            id: "special-k-injection-crash".to_string(),
            severity: Severity::Warning,
            category: "special-k".to_string(),
            title: "Special K crashed this game".to_string(),
            detail: format!(
                "Special K at {} is not blacklisting {} and injects its DLL on launch; profile `{profile}` has a crash log at {crash_log}.",
                status.root, injected.root
            ),
            evidence: vec![injected.root.clone(), crash_log.clone()],
            suppressed: false,
            suggested_fix: Some(
                "Add this game to Special K's blacklist, or stop its global injection in SKIF, then relaunch. If Special K's features are wanted, tune its profile (for example raise GlobalInjectDelay) and retest."
                    .to_string(),
            ),
        });
        return;
    }
    findings.push(Finding {
        id: "special-k-injects".to_string(),
        severity: Severity::Info,
        category: "special-k".to_string(),
        title: "Special K will inject into this game".to_string(),
        detail: format!(
            "Special K at {} does not blacklist {} and has a profile `{profile}`; while global injection is running, its DLL loads into every launch.",
            status.root, injected.root
        ),
        evidence: vec![injected.root.clone()],
        suppressed: false,
        suggested_fix: Some(
            "If the game crashes at startup, add it to Special K's blacklist or stop global injection in SKIF."
                .to_string(),
        ),
    });
}

fn collect_adapter_doctor_report(
    game_root: &Path,
    runtime_root: &Path,
) -> Result<DoctorReport, AppError>
{
    if let Some(install) = discover_install_at(game_root)
    {
        match install.adapter
        {
            GameAdapterId::GtaIv => return Ok(collect_gta_iv_doctor(game_root, &install)),
            GameAdapterId::GtaV => return Ok(collect_gta_v_doctor(game_root, &install)),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => {
                return Ok(collect_saints_row_doctor(game_root, &install));
            }
            GameAdapterId::GtaSa => {}
        }
    }
    let mut findings = Vec::new();
    collect_infrastructure_findings(game_root, runtime_root, &mut findings);
    collect_version_findings(runtime_root, &mut findings);
    collect_cleo_findings(runtime_root, &mut findings);
    collect_modloader_log_findings(runtime_root, &mut findings);
    let activated_profile = collect_modloader_ini_findings(game_root, runtime_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_dependency_findings(runtime_root, &mut findings);
    collect_baseline_findings(game_root, &mut findings);
    collect_modloader_stale_findings(game_root, &mut findings);
    collect_unmanaged_modloader_findings(game_root, runtime_root, &mut findings);
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, runtime_root, &mut findings);
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    let profile = read_active_profile(game_root);
    return Ok(DoctorReport::new(DoctorReportSeed {
            game_root,
            profile,
            activated_profile,
            findings,
            latest_journal,
            last_run,
        }));
}

/// Report the resolved save folder and how many saves it holds. A supported
/// game with no resolvable folder is a warning: snapshots cannot be taken.
fn collect_save_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let policy = resolve_save_policy(game_root, &profile, &SavePolicyOverrides::default());
    let Some(root) = &policy.save_root else
    {
        if crate::prelude::discover_install_at(game_root).is_some()
        {
            FindingDraft::new(
                "saves",
                "saves.unresolved",
                Severity::Warning,
                "Save folder could not be found",
            )
            .detail("The adapter could not locate this game's save directory, so save snapshots cannot be taken. Set `save_root` in the config or pass `--save-root`.")
            .push(findings);
        }
        return;
    };
    let Ok(saves) = scan_saves_for_adapter(root, policy.adapter) else {
        return;
    };
    if saves.is_empty()
    {
        FindingDraft::new(
            "saves",
            "saves.empty",
            Severity::Info,
            "Save folder found but no saves yet",
        )
        .detail(root.display().to_string())
        .push(findings);
        return;
    }
    FindingDraft::new(
        "saves",
        "saves.found",
        Severity::Info,
        &format!("{} save file(s) found", saves.len()),
    )
    .detail(root.display().to_string())
    .push(findings);
}

fn summarize_findings(findings: &[Finding]) -> DoctorSummary
{
    let mut summary = DoctorSummary::default();
    for finding in findings.iter().filter(|finding| !finding.suppressed)
    {
        match finding.severity
        {
            Severity::Info => summary.infos += 1,
            Severity::Warning => summary.warnings += 1,
            Severity::Error => summary.errors += 1,
        }
    }
    return summary;
}

/// Warning for an in-place package whose recorded source folder has vanished:
/// the plan cannot read it, so the run would silently miss that content.
fn collect_local_package_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let Ok(packages) = collect_local_packages(game_root, &profile) else {
        return;
    };
    for package in packages.iter().filter(|package| !package.source_exists)
    {
        FindingDraft::new(
            "local-packages",
            &format!("local-packages.{}.source-missing", package.id),
            Severity::Warning,
            "In-place package source is missing",
        )
        .detail(format!(
            "`{}` ({}) points at a folder that no longer exists, so a run cannot materialize its content.",
            package.id, package.kind
        ))
        .evidence(vec![package.source.clone()])
        .fix("Re-link or re-import the package, or remove it with `mod remove`.")
        .push(findings);
    }
}
