/// A profile bound to a set whose active revision is machine state would fail
/// at the next materialize. New bindings are refused; this catches bindings
/// made before that rule, or a set whose active revision was imported later.
fn collect_bound_save_set_findings(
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
    let Some(set) = super::save_sets::profile_save_set(&profile)
    else
    {
        return;
    };
    let Ok(index) = super::save_sets::read_save_set_index(game_root, &set)
    else
    {
        return;
    };
    let Some(active) = index.active.as_deref()
    else
    {
        return;
    };
    let Some(revision) = index
        .revisions
        .iter()
        .find(|revision| revision.id == active)
    else
    {
        return;
    };
    let provider = revision
        .capture_provider
        .as_deref()
        .unwrap_or("save-file");
    let Some(descriptor) =
        super::capture_bridge::capture_provider_descriptor(provider)
    else
    {
        return;
    };
    if descriptor.file_state
    {
        return;
    }
    findings.push(Finding {
        id: "saves.bound-machine-state".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "The bound save set cannot be played".to_string(),
        detail: format!(
            "profile `{profile_name}` binds `{set}`, whose active revision `{active}` was captured \
             by `{}` and does not represent save files. Make a save-file/runtime revision active \
             or bind another set before launching",
            descriptor.kind
        ),
        evidence: vec![set, active.to_string()],
        suppressed: false,
        suggested_fix: Some("saves set bind".to_string()),
    });
}

/// The newest managed save session for the active profile. Environment launches
/// write only this record; `run.last_run` comes from journals and cannot see
/// them, so a crashed environment launch otherwise looks like no run at all.
fn latest_environment_session(game_root: &Path, profile: &str) -> Option<SaveSession>
{
    return list_sessions(game_root)
        .into_iter()
        .filter(|session| session.profile == profile && session.backend == "environment")
        .max_by_key(|session| session.updated_unix);
}

/// When the environment session is newer than the last journal, it is the last
/// run. Replace the journal-derived `run.*` finding so "Last run failed" cannot
/// name a run the user already left behind.
fn report_environment_session_as_last_run(report: &mut DoctorReport)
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
fn is_environment_session_newer(report: &DoctorReport) -> bool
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
fn report_special_k_local(report: &mut DoctorReport, game_root: &Path)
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

/// Save revisions whose files exist in neither the shared object store nor
/// their legacy `roots/` copies cannot be restored. Materialize refuses them
/// up front; doctor names the damage before a user discovers it during a play
/// session.
/// One save revision's manifest, checked for missing artifacts and objects.
struct RevisionScan<'a>
{
    revision: &'a serde_json::Value,
    set_name: &'a str,
    set_path: &'a Path,
    objects: &'a Path,
}
