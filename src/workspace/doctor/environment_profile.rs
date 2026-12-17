//! Findings for environment-mode profiles: their built tree, their save session and their local Special K wrapper.

use super::{state_directory, FindingDraft, human_bytes, Path, Finding, load_profile_for_edit, profile_deployment, DeploymentMode, environment_status, Severity, SaveSession, list_sessions, DoctorReport, fs, UNIX_EPOCH, PathBuf, read_active_profile};

/// Environment-mode profiles are diagnosed before Play tries to use the
/// environment: missing, stale, hardlink-based or recipe-less builds are named
/// with the action that fixes them.
pub(super) fn collect_environment_deployment_findings(
    game_root: &Path,
    profile_name: &str,
    findings: &mut Vec<Finding>,
)
{
    let Ok(profile) = load_profile_for_edit(game_root, profile_name)
    else
    {
        return;
    };
    if profile_deployment(&profile) != DeploymentMode::Environment
    {
        return;
    }
    let Ok(status) = environment_status(game_root, profile_name)
    else
    {
        return;
    };
    if !status.built
    {
        findings.push(Finding {
            id: "environment.missing".to_string(),
            severity: Severity::Warning,
            category: "environment".to_string(),
            title: "Environment mode is selected but no environment is built".to_string(),
            detail: "Play builds one on the next launch, or run `environment build`"
                .to_string(),
            evidence: vec![status.environment_root],
            suppressed: false,
            suggested_fix: Some("environment build".to_string()),
        });
        return;
    }
    if status.stale
    {
        findings.push(Finding {
            id: "environment.stale".to_string(),
            severity: Severity::Warning,
            category: "environment".to_string(),
            title: "The environment is stale".to_string(),
            detail: if status.game_version_changed
            {
                "the installed game version changed since the environment was built; rebuild before launching"
            }
            else
            {
                "the profile changed since the environment was built; rebuild before launching"
            }
            .to_string(),
            evidence: vec![status.environment_root.clone()],
            suppressed: false,
            suggested_fix: Some("environment rebuild".to_string()),
        });
    }
    if !status.write_isolated
    {
        findings.push(Finding {
            id: "environment.hardlinked".to_string(),
            severity: Severity::Info,
            category: "environment".to_string(),
            title: "The environment shares the game's large assets with the install".to_string(),
            detail: "the game's large read-only assets (archives, models, audio) are hardlinked to the install rather than copied; files the game writes are copies. `environment rebuild --copy` makes a full copy".to_string(),
            evidence: vec![status.environment_root.clone()],
            suppressed: false,
            suggested_fix: Some("environment rebuild".to_string()),
        });
    }
    if status
        .manifest
        .as_ref()
        .is_some_and(|manifest| manifest.recipe_sha256.is_empty())
    {
        findings.push(Finding {
            id: "environment.recipe-missing".to_string(),
            severity: Severity::Info,
            category: "environment".to_string(),
            title: "The environment has no recipe digest".to_string(),
            detail: "an older build recorded no reproducibility digest; rebuild to record one"
                .to_string(),
            evidence: vec![status.environment_root],
            suppressed: false,
            suggested_fix: Some("environment rebuild".to_string()),
        });
    }
}

/// The newest managed save session for the active profile. Environment launches
/// write only this record; `run.last_run` comes from journals and cannot see
/// them, so a crashed environment launch otherwise looks like no run at all.
pub(super) fn latest_environment_session(game_root: &Path, profile: &str) -> Option<SaveSession>
{
    return list_sessions(game_root)
        .into_iter()
        .filter(|session| session.profile == profile && session.backend == "environment")
        .max_by_key(|session| session.updated_unix);
}

/// When the environment session is newer than the last journal, it is the last
/// run. Replace the journal-derived `run.*` finding so "Last run failed" cannot
/// name a run the user already left behind.
pub(super) fn report_environment_session_as_last_run(report: &mut DoctorReport)
{
    if !is_environment_session_newer(report)
    {
        return;
    }
    let Some(session) = report.latest_session.clone()
    else
    {
        return;
    };
    report.findings.retain(|finding| !finding.id.starts_with("run."));
    let succeeded = session.game.exit_code == Some(0);
    report.findings.push(Finding {
        id: if succeeded
        {
            "run.environment_success".to_string()
        }
        else
        {
            "run.environment_failed".to_string()
        },
        severity: if succeeded { Severity::Info } else { Severity::Warning },
        category: "run".to_string(),
        title: if succeeded
        {
            "Last environment session exited successfully"
        }
        else
        {
            "Last environment session exited with an error"
        }
        .to_string(),
        detail: format!(
            "{} state={} exit={:?}",
            session.session_id, session.state, session.game.exit_code
        ),
        evidence: vec![session.session_id.clone()],
        suppressed: false,
        suggested_fix: if succeeded
        {
            None
        }
        else
        {
            Some("Run `last-run` for the session notes and log tails.".to_string())
        },
    });
}

/// Whether the environment session is newer than the last journaled run, so it
/// is the one that describes the latest launch.
pub(super) fn is_environment_session_newer(report: &DoctorReport) -> bool
{
    let Some(session) = &report.latest_session
    else
    {
        return false;
    };
    let journal_unix = report
        .latest_journal
        .as_deref()
        .and_then(|journal| fs::metadata(journal).ok())
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs());
    return journal_unix.is_none_or(|unix| session.updated_unix > unix);
}

/// When the profile uses the manager-owned local Special K wrapper, the global
/// injector finding is no longer the live risk: the game loads its own d3d9
/// proxy, which the global injector detects and leaves alone. Report that mode
/// instead of leaving the global-crash warning in place.
pub(super) fn report_special_k_local(report: &mut DoctorReport, game_root: &Path)
{
    let Ok(status) =
        crate::workspace::special_k_local_status(game_root, &report.profile, None)
    else
    {
        return;
    };
    if !status.enabled
    {
        return;
    }
    report.findings.retain(|finding| {
        finding.id != "special-k-injection-crash" && finding.id != "special-k-injects"
    });
    report.findings.push(Finding {
        id: "special-k-local".to_string(),
        severity: Severity::Info,
        category: "special-k".to_string(),
        title: "Special K runs locally in this environment".to_string(),
        detail: "The environment loads Special K as a d3d9.dll proxy with a tuned config (D3D9 only; D3D11/DDraw and Steam API hooks off), so global injection is bypassed.".to_string(),
        evidence: status
            .environment_root
            .into_iter()
            .chain(status.proxy)
            .collect(),
        suppressed: false,
        suggested_fix: None,
    });
}

/// The root an environment profile actually runs from. Native profiles and
/// environment profiles without a built tree report their own install.
pub(crate) fn environment_runtime_root(game_root: &Path) -> Option<PathBuf>
{
    let profile = read_active_profile(game_root);
    let profile_json = load_profile_for_edit(game_root, &profile).ok()?;
    if profile_deployment(&profile_json) != DeploymentMode::Environment
    {
        return None;
    }
    let status = environment_status(game_root, &profile).ok()?;
    if !status.built
    {
        return None;
    }
    return Some(PathBuf::from(status.environment_root));
}

/// A built environment whose profile no longer exists is a full copy of the
/// game that nothing reaches again: no launch, rebuild or gc names it, and
/// the environment views list only profiles that exist. A backup restore
/// drops profiles created after the backup and leaves their environments; so
/// did deleting or renaming a profile before its environment was retired with
/// it, and so does removing a profile file by hand. Each is named with its
/// size and the command that moves it to the trash.
pub(super) fn collect_orphaned_environment_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let state = state_directory(game_root);
    let Ok(entries) = fs::read_dir(state.join("deployments")) else {
        return;
    };
    let profiles = state.join("profiles");
    let mut orphaned: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| (entry.file_name().to_string_lossy().to_string(), entry.path()))
        // A name starting with a dot is a build still staging.
        .filter(|(name, path)| !name.starts_with('.') && path.join("root").is_dir())
        .filter(|(name, _)| !profiles.join(format!("{name}.json")).is_file())
        .collect();
    orphaned.sort();
    for (name, path) in orphaned
    {
        let bytes = super::super::snapshot_age::tree_bytes(&path);
        FindingDraft::new(
            "environment",
            &format!("environment.{name}.orphaned"),
            Severity::Warning,
            &format!("environment `{name}` has no profile"),
        )
        .detail(format!(
            "deployments/{name} holds a built environment ({}) whose profile no longer exists; nothing launches, rebuilds or cleans it up.",
            human_bytes(bytes)
        ))
        .evidence(vec![path.display().to_string()])
        .fix(format!(
            "Run `environment delete {name} --yes` to move it to the trash, or restore its profile (`backup list`, `trash list`)."
        ))
        .push(findings);
    }
}
