//! Findings for environment-mode profiles: their built tree, their save session and their local Special K wrapper.

use super::in_words::how_it_ended;
use super::{state_directory, FindingDraft, human_bytes, Path, Finding, load_profile_for_edit, profile_deployment, DeploymentMode, environment_status, Fact, Severity, SaveSession, list_sessions, DoctorReport, fs, UNIX_EPOCH, PathBuf, read_active_profile};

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
            title: "The isolated copy of the game is not built yet".to_string(),
            detail: "This profile is played from a copy beside the game. Play builds it before the first launch."
                .to_string(),
            evidence: vec![status.environment_root],
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(format!("Press Play, or build it now: \"Isolated environment\" on the Play page, or `environment build {profile_name}`.")),
        });
        return;
    }
    if status.stale
    {
        findings.push(Finding {
            id: "environment.stale".to_string(),
            severity: Severity::Warning,
            category: "environment".to_string(),
            title: "The isolated copy of the game is out of date".to_string(),
            detail: if status.game_version_changed
            {
                "The game has another version than when the copy was built."
            }
            else
            {
                "The profile changed after the copy was built."
            }
            .to_string(),
            evidence: vec![status.environment_root.clone()],
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(format!("Rebuild it before you play: \"Isolated environment\" on the Play page, or `environment rebuild {profile_name}`.")),
        });
    }
    if !status.write_isolated
    {
        findings.push(Finding {
            id: "environment.hardlinked".to_string(),
            severity: Severity::Info,
            category: "environment".to_string(),
            title: "The isolated copy shares its large files with the game".to_string(),
            detail: "Archives, models and sounds are the same files on the disk as those of the game, which saves room. Files that the game writes are copies of their own.".to_string(),
            evidence: vec![status.environment_root.clone()],
            suppressed: false,
            put_aside: false,
            fact: Some(Fact::new("Isolated copy", "shares its large files with the game")),
            install_from: None,
            suggested_fix: Some(format!("`environment rebuild {profile_name} --copy` makes one that shares nothing.")),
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
            title: "The isolated copy was built by an older version of the manager".to_string(),
            detail: "It has no record of what it was made of, so it cannot be compared with another one."
                .to_string(),
            evidence: vec![status.environment_root],
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(format!("Rebuild it when you have the time: \"Isolated environment\" on the Play page, or `environment rebuild {profile_name}`.")),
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
            "The last run ended well"
        }
        else
        {
            "The last run ended with an error"
        }
        .to_string(),
        detail: how_it_ended(session.game.exit_code),
        evidence: vec![format!("session {} ({})", session.session_id, session.state)],
        suppressed: false,
        put_aside: false,
        fact: succeeded.then(|| return Fact::new("Last run", "ended well")),
        install_from: None,
        suggested_fix: if succeeded
        {
            None
        }
        else
        {
            Some("The Telemetry page lists every run, and `last-run` shows the notes of this one and the end of its logs.".to_string())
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
    report.findings.extend(super::tool_findings(
        "special_k_local",
        game_root,
        serde_json::json!({
            "environment_root": status.environment_root,
            "proxy": status.proxy,
        }),
    ));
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
            &format!("The isolated copy {name} has no profile any more"),
        )
        .detail(format!(
            "It takes {} on the disk, and nothing plays it, rebuilds it or cleans it up.",
            human_bytes(bytes)
        ))
        .evidence(vec![path.display().to_string()])
        .fix(format!(
            "Move it to the trash with `environment delete {name} --yes`, or bring its profile back (`backup list`, `trash list`)."
        ))
        .push(findings);
    }
}
