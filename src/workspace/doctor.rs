use crate::prelude::*;

/// Exit code used when findings exist but none is an error.
const WARNING_EXIT_CODE: i32 = 2;
/// How many sample items each kind of finding lists as evidence.
const EVIDENCE_LIMIT: usize = 5;
const EVIDENCE_LIMIT_LONG: usize = 10;
/// Sample limits for provider, changed-file and conflict evidence.
const PROVIDER_SAMPLE_LIMIT: usize = 3;
const CHANGED_SAMPLE_LIMIT: usize = 8;
/// `print_tail` shows this many trailing log lines.
const LOG_TAIL_LINES: usize = 30;
/// The built-in infrastructure checks precede any configured extras.
const BUILTIN_INFRASTRUCTURE_CHECKS: usize = 7;
/// How many ModLoader log findings one report lists.
const LOG_FINDING_LIMIT: usize = 25;
/// Steam's state flag meaning the app still needs an update.
const STEAM_STATE_UPDATE_REQUIRED: u64 = 4;
/// A crash-dump timestamp is `YYYYMMDDHHMMSS`.
const DUMP_TIMESTAMP_BYTES: usize = 14;
const DUMP_YEAR_AT: usize = 0;
const DUMP_MONTH_AT: usize = 4;
const DUMP_DAY_AT: usize = 6;
const DUMP_HOUR_AT: usize = 8;
const DUMP_MINUTE_AT: usize = 10;
const DUMP_SECOND_AT: usize = 12;
/// The split `YYYYMMDD-HHMMSS` halves.
const SPLIT_DATE_DIGITS: usize = 8;
const SPLIT_TIME_DIGITS: usize = 6;

/// How serious a doctor finding is. Suppressed findings are still present in the
/// JSON report but do not affect the summary or exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Severity
{
    Info,
    Warning,
    Error,
}

impl Severity
{
    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
    }
}

/// One evidence-backed health finding. `id` is stable so the UI can group or
/// link findings; `evidence` holds paths/log excerpts rather than prose only.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Finding
{
    pub(crate) id: String,
    pub(crate) severity: Severity,
    pub(crate) category: String,
    pub(crate) title: String,
    pub(crate) detail: String,
    pub(crate) evidence: Vec<String>,
    pub(crate) suppressed: bool,
    pub(crate) suggested_fix: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DoctorSummary
{
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
    pub(crate) infos: usize,
}

/// A complete, serializable health report for one game folder.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DoctorReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) generated_unix: u64,
    pub(crate) profile: String,
    pub(crate) activated_profile: Option<String>,
    pub(crate) summary: DoctorSummary,
    pub(crate) findings: Vec<Finding>,
    pub(crate) latest_journal: Option<String>,
    pub(crate) last_run: Option<RunOutcome>,
    /// The newest managed save session for the active profile. Environment
    /// launches have no journal, so this is the only record of their exit.
    pub(crate) latest_session: Option<SaveSession>,
    /// The tree an environment profile actually launched, when it has one.
    pub(crate) environment_root: Option<String>,
}

/// The inputs a doctor report is built from.
struct DoctorReportSeed<'a>
{
    game_root: &'a Path,
    profile: String,
    activated_profile: Option<String>,
    findings: Vec<Finding>,
    latest_journal: Option<String>,
    last_run: Option<RunOutcome>,
}

impl DoctorReport
{
    fn new(seed: DoctorReportSeed<'_>) -> Self
    {
        let DoctorReportSeed {
            game_root,
            profile,
            activated_profile,
            findings,
            latest_journal,
            last_run,
        } = seed;
        return Self {
            version: 1,
            game_root: game_root.display().to_string(),
            generated_unix: unix_now(),
            profile,
            activated_profile,
            summary: summarize_findings(&findings),
            findings,
            latest_journal,
            last_run,
            latest_session: None,
            environment_root: None,
        };
    }

    /// Add findings computed after the adapter report (shared checks) and keep
    /// the summary truthful.
    fn append_findings(&mut self, findings: Vec<Finding>)
    {
        self.findings.extend(findings);
        self.summary = summarize_findings(&self.findings);
    }

    /// 0 healthy, 1 errors, 2 warnings-only. `strict` promotes warnings to 1.
    pub(crate) fn exit_code(&self, strict: bool) -> i32
    {
        if self.summary.errors > 0
        {
            return 1;
        }
        if self.summary.warnings > 0
        {
            return if strict { 1 } else { WARNING_EXIT_CODE };
        }
        return 0;
    }

    pub(crate) fn print_text(&self, show_suppressed: bool)
    {
        println!("SA Mod Manager doctor");
        println!("game: {}", self.game_root);
        println!(
            "summary: {} error(s), {} warning(s), {} info(s)",
            self.summary.errors, self.summary.warnings, self.summary.infos
        );
        println!("profile: {}", self.profile);
        if let Some(activated) = &self.activated_profile
        {
            println!("activated ModLoader profile: {activated}");
        }
        for finding in &self.findings
        {
            if finding.suppressed && !show_suppressed
            {
                continue;
            }
            let suffix = if finding.suppressed { " (suppressed)" } else { "" };
            println!(
                "[{}] {}{}",
                finding.severity.label(),
                finding.title,
                suffix
            );
            println!("  {}", finding.detail);
            for evidence in &finding.evidence
            {
                println!("  evidence: {evidence}");
            }
            if let Some(fix) = &finding.suggested_fix
            {
                println!("  fix: {fix}");
            }
        }
        if let Some(root) = &self.environment_root
        {
            println!("environment: {root}");
        }
        if let Some(session) = &self.latest_session
        {
            println!(
                "latest environment session: {} (state {}, exit {:?}, started {})",
                session.session_id,
                session.state,
                session.game.exit_code,
                human_datetime(session.started_unix)
            );
        }
        if let Some(journal) = &self.latest_journal
        {
            println!("latest journal: {journal}");
        }
        if let Some(last_run) = &self.last_run
        {
            println!(
                "last journaled run: {} ({}, exit {:?}, {} ms)",
                last_run.txid,
                last_run.result,
                last_run.exit_code,
                last_run.duration_ms.unwrap_or(0)
            );
        }
    }
}

/// Collect the current health report. Read-only: this never mutates the game or
/// manager state; `--fix` is a separate, explicit action.
pub(crate) fn collect_doctor_report(game_root: &Path) -> Result<DoctorReport, AppError>
{
    let runtime_root = environment_runtime_root(game_root)
        .unwrap_or_else(|| game_root.to_path_buf());
    let mut report = collect_adapter_doctor_report(game_root, &runtime_root)?;
    // Adapter-independent: a broken in-place package is a health problem for
    // any game, and the development loop depends on the source folder existing.
    let mut findings = Vec::new();
    collect_local_package_findings(game_root, &mut findings);
    collect_environment_deployment_findings(
        game_root,
        &report.profile,
        &mut findings,
    );
    collect_version_history_findings(game_root, &mut findings);
    collect_save_set_findings(game_root, &mut findings);
    collect_bound_save_set_findings(game_root, &report.profile, &mut findings);
    report.append_findings(findings);
    let special_k_root = default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir());
    // These read the findings already present (including adapter findings), so
    // a runtime file the adapter already named is not reported twice.
    collect_environment_integration_findings(
        game_root,
        special_k_root.as_deref(),
        &mut report.findings,
    );
    collect_runtime_layer_findings(game_root, &runtime_root, &mut report.findings);
    collect_bootstrap_install_findings(game_root, &mut report.findings);
    collect_game_compat_findings(game_root, &mut report.findings);
    collect_trash_findings(game_root, &mut report.findings);
    collect_orphaned_environment_findings(game_root, &mut report.findings);
    collect_state_backup_findings(game_root, &mut report.findings);
    collect_save_session_findings(game_root, &mut report.findings);
    report.latest_session = latest_environment_session(game_root, &report.profile);
    report.environment_root = environment_runtime_root(game_root)
        .map(|path| path.display().to_string());
    report_environment_session_as_last_run(&mut report);
    report_special_k_local(&mut report, game_root);
    // These collectors append directly so they can see (and not repeat) the
    // adapter's findings; recompute the summary so it counts them too.
    report.summary = summarize_findings(&report.findings);
    return Ok(report);
}

/// Environment-mode profiles are diagnosed before Play tries to use the
/// environment: missing, stale, hardlink-based or recipe-less builds are named
/// with the action that fixes them.
fn collect_environment_deployment_findings(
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
            severity: Severity::Warning,
            category: "environment".to_string(),
            title: "The environment is not write-isolated".to_string(),
            detail: "base files are hardlinked (--hardlink), so an in-place write through the environment can reach the install; rebuild without --hardlink for a barrier".to_string(),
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

fn collect_save_set_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let sets_root = super::save_sets::save_sets_root(game_root);
    let objects = super::save_sets::save_objects_root(game_root);
    let Ok(entries) = fs::read_dir(&sets_root)
    else
    {
        return;
    };
    let mut damaged = Vec::new();
    let mut missing_artifacts = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || entry.file_name().to_string_lossy() == "objects"
        {
            continue;
        }
        let index_path = path.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        let Ok(index) = serde_json::from_str::<serde_json::Value>(&text)
        else
        {
            continue;
        };
        let set_name = index
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| {
                // Borrowed from the directory entry; kept alive by `path`.
                path.file_name().and_then(|name| name.to_str()).unwrap_or("set")
            });
        let Some(revisions) = index.get("revisions").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        for revision in revisions
        {
            scan_save_revision(
                RevisionScan {
                    revision,
                    set_name,
                    set_path: &path,
                    objects: &objects,
                },
                &mut missing_artifacts,
                &mut damaged,
            );
        }
    }
    if !missing_artifacts.is_empty()
    {
        findings.push(Finding {
            id: "saves.linked-artifact-missing".to_string(),
            severity: Severity::Warning,
            category: "saves".to_string(),
            title: "Linked experiment artifacts are missing".to_string(),
            detail: format!(
                "{} artifact(s) linked to save revisions no longer exist at their recorded \
                 path; experiment provenance cannot be verified. Re-link the artifact or \
                 restore it where its owning tool keeps it",
                missing_artifacts.len()
            ),
            evidence: missing_artifacts,
            suppressed: false,
            suggested_fix: Some("saves set link".to_string()),
        });
    }
    if damaged.is_empty()
    {
        return;
    }
    findings.push(Finding {
        id: "saves.objects-missing".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "Save history files are missing from storage".to_string(),
        detail: format!(
            "{} save file(s) in history have no stored object and no legacy copy; restoring those \
             revisions will refuse. Re-capture the set from live saves or keep a current backup",
            damaged.len()
        ),
        evidence: damaged,
        suppressed: false,
        suggested_fix: Some("saves set capture".to_string()),
    });
}

/// Record missing linked artifacts and damaged object references for a revision.
fn scan_save_revision(
    scan: RevisionScan<'_>,
    missing_artifacts: &mut Vec<String>,
    damaged: &mut Vec<String>,
)
{
    let RevisionScan {
        revision,
        set_name,
        set_path,
        objects,
    } = scan;
    let Some(id) = revision.get("id").and_then(serde_json::Value::as_str) else {
        return;
    };
    let revision_dir = set_path.join("revisions").join(id);
    if let Some(artifacts) = revision
        .get("linked_artifacts")
        .and_then(serde_json::Value::as_array)
    {
        for artifact in artifacts
        {
            let Some(artifact_path) = artifact
                .get("path")
                .and_then(serde_json::Value::as_str)
            else
            {
                continue;
            };
            if !Path::new(artifact_path).exists()
            {
                missing_artifacts.push(format!("{set_name}: {id} ({artifact_path})"));
            }
        }
    }
    let Some(roots) = revision.get("roots").and_then(serde_json::Value::as_array)
    else
    {
        return;
    };
    for (root_index, root) in roots.iter().enumerate()
    {
        let Some(files) = root.get("files").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        for file in files
        {
            let Some(sha) = file.get("sha256").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(relative) = file.get("path").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if objects.join(safe_name(sha)).is_file()
            {
                continue;
            }
            let legacy = revision_dir
                .join("roots")
                .join(root_index.to_string())
                .join(relative);
            if legacy.is_file()
            {
                continue;
            }
            damaged.push(format!("{set_name}: {id} ({relative})"));
        }
    }
}

/// A version-history index entry whose snapshot directory is gone cannot be
/// rolled back to. Pruning reconciles these, but doctor should say so before a
/// user relies on the rollback target.
fn collect_version_history_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let library = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library)
    else
    {
        return;
    };
    let mut damaged = Vec::new();
    for entry in entries.flatten()
    {
        let versions = entry.path().join("versions");
        let index_path = versions.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        let Ok(index) = serde_json::from_str::<serde_json::Value>(&text)
        else
        {
            continue;
        };
        let Some(items) = index.get("entries").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        let mod_id = entry.file_name().to_string_lossy().to_string();
        for item in items
        {
            let Some(key) = item.get("key").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if !versions.join(key).join("source").is_dir()
            {
                damaged.push(format!("{mod_id}: {key}"));
            }
        }
    }
    if damaged.is_empty()
    {
        return;
    }
    findings.push(Finding {
        id: "updates.version-history-damaged".to_string(),
        severity: Severity::Warning,
        category: "updates".to_string(),
        title: "Captured versions are missing their snapshots".to_string(),
        detail: format!(
            "{} version history entr(ies) name a snapshot directory that is gone; rolling back to \
             them would fail. `update gc` reconciles the index",
            damaged.len()
        ),
        evidence: damaged,
        suppressed: false,
        suggested_fix: Some("update gc".to_string()),
    });
}

/// An interrupted managed save session is never left silent: recovery captures
/// the progress made in the game before restoring the pre-session live set.
fn collect_save_session_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(session) = super::save_session::active_session(game_root) else {
        return;
    };
    findings.push(Finding {
        id: "saves.interrupted".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "An interrupted managed save session was found".to_string(),
        detail: format!(
            "session {} (set {}, state {}) did not finish; run `saves session recover` to capture the progress made in the game and restore the previous live saves",
            session.session_id, session.save_set, session.state
        ),
        evidence: session
            .roots
            .iter()
            .map(|root| root.path.clone())
            .collect(),
        suppressed: false,
        suggested_fix: Some("saves session recover".to_string()),
    });
}

/// The installed game version and any enabled mod that explicitly declares it
/// unsupported. A heuristic/unconfirmed range warns; an explicit `block` range
/// is an error, matching preflight.
fn collect_game_compat_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(refresh) = super::game_compat::refresh_game_version(game_root) else {
        return;
    };
    let mut detail = format!("{} ({})", refresh.info.display, refresh.info.variant);
    if let Some(build) = refresh.info.build_id
    {
        detail.push_str(&format!("; steam build {build}"));
    }
    findings.push(Finding {
        id: "game-version".to_string(),
        severity: Severity::Info,
        category: "runtime".to_string(),
        title: "Installed game version".to_string(),
        detail,
        evidence: refresh.info.evidence.clone(),
        suppressed: false,
        suggested_fix: None,
    });
    if refresh.changed
    {
        findings.push(Finding {
            id: "game-version-changed".to_string(),
            severity: Severity::Warning,
            category: "compatibility".to_string(),
            title: "The game version changed since it was last recorded".to_string(),
            detail: format!(
                "{} -> {}; re-check mod compatibility",
                refresh
                    .previous_display
                    .clone()
                    .unwrap_or_else(|| "(unknown)".to_string()),
                refresh.info.display
            ),
            evidence: refresh.info.evidence.clone(),
            suppressed: false,
            suggested_fix: Some(
                "run `game version` and review `mod compat <id> --check`".to_string(),
            ),
        });
    }
    let profile_name = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let evaluation =
            super::game_compat::evaluate_mod_game_compat(&config, &refresh.info);
        if evaluation.status
            != super::game_compat::GameCompatStatus::ExplicitIncompatible
        {
            continue;
        }
        let block =
            evaluation.policy.eq_ignore_ascii_case("block") && evaluation.explicit;
        findings.push(Finding {
            id: "mod-game-compat".to_string(),
            severity: if block
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            },
            category: "compatibility".to_string(),
            title: format!(
                "{} is incompatible with the installed game",
                config.id
            ),
            detail: evaluation.reason.clone(),
            evidence: evaluation
                .evidence
                .clone()
                .map(|evidence| vec![evidence])
                .unwrap_or_default(),
            suppressed: false,
            suggested_fix: Some(format!(
                "run `mod compat {} --check`, then override or disable the mod",
                config.id
            )),
        });
    }
}

/// Recorded bootstrap installs whose files changed or vanished. Uninstall
/// refuses in that state, so the user needs to know before they try.
fn collect_bootstrap_install_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    for install in collect_bootstrap_installs(game_root)
    {
        if install.in_progress
        {
            findings.push(Finding {
                id: "bootstrap-install-incomplete".to_string(),
                severity: Severity::Warning,
                category: "runtime".to_string(),
                title: "Bootstrap operation was interrupted".to_string(),
                detail: format!(
                    "bootstrap install `{}` never finished installing or uninstalling; the files it records are still recoverable.",
                    install.mod_id
                ),
                evidence: install
                    .files
                    .iter()
                    .filter(|file| file.state != "unchanged")
                    .take(EVIDENCE_LIMIT)
                    .map(|file| format!("{}: {}", file.state, file.destination))
                    .collect(),
                suppressed: false,
                suggested_fix: Some(format!(
                    "Run `bootstrap-uninstall {}` to restore the originals it recorded, then install again",
                    install.mod_id
                )),
            });
            continue;
        }
        let drifted = install.changed + install.missing;
        if drifted == 0
        {
            continue;
        }
        findings.push(Finding {
            id: "bootstrap-install-drift".to_string(),
            severity: Severity::Warning,
            category: "runtime".to_string(),
            title: "Bootstrap-installed files changed or missing".to_string(),
            detail: format!(
                "bootstrap install `{}` has {drifted} file(s) changed or missing since it was installed; uninstall will refuse until they are addressed.",
                install.mod_id
            ),
            evidence: install
                .files
                .iter()
                .filter(|file| file.state != "unchanged")
                .take(EVIDENCE_LIMIT)
                .map(|file| format!("{}: {}", file.state, file.destination))
                .collect(),
            suppressed: false,
            suggested_fix: Some(format!(
                "Reinstall with `bootstrap-install {}` or restore the files and run `bootstrap-uninstall {}`",
                install.mod_id, install.mod_id
            )),
        });
    }
}

/// A trash batch left mid-move holds the only copy of the paths it moved.
/// Emptying the trash skips it, so the user needs to know to restore it.
fn collect_trash_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(batches) = super::trash::list_trash(game_root) else
    {
        return;
    };
    for batch in batches.iter().filter(|batch| batch.in_progress)
    {
        findings.push(Finding {
            id: "trash-batch-incomplete".to_string(),
            severity: Severity::Warning,
            category: "trash".to_string(),
            title: "A trash batch was interrupted".to_string(),
            detail: format!(
                "trash batch `{}` records {} path(s) whose move or restore did not finish; emptying the trash will not touch it.",
                batch.name,
                batch.entries.len()
            ),
            evidence: batch
                .entries
                .iter()
                .take(EVIDENCE_LIMIT)
                .map(|entry| entry.original.clone())
                .collect(),
            suppressed: false,
            suggested_fix: Some(format!(
                "Run `trash restore {}` to move the recorded paths back",
                batch.name
            )),
        });
    }
}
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
/// Render the timestamp embedded in a crash-dump name (`sr2_pc.exe.20261121210612.dmp`
/// or `SRTTR_20261122-130045`) as `YYYY-MM-DD HH:MM:SS`.
fn format_dump_timestamp(name: &str) -> Option<String>
{
    let bytes = name.as_bytes();
    let format = |digits: &str| {
        format!(
            "{}-{}-{} {}:{}:{} UTC",
            &digits[DUMP_YEAR_AT..DUMP_MONTH_AT],
            &digits[DUMP_MONTH_AT..DUMP_DAY_AT],
            &digits[DUMP_DAY_AT..DUMP_HOUR_AT],
            &digits[DUMP_HOUR_AT..DUMP_MINUTE_AT],
            &digits[DUMP_MINUTE_AT..DUMP_SECOND_AT],
            &digits[DUMP_SECOND_AT..DUMP_TIMESTAMP_BYTES]
        )
    };
    for start in 0..bytes.len().saturating_sub(DUMP_TIMESTAMP_BYTES - 1)
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if bytes[start..start + DUMP_TIMESTAMP_BYTES].iter().all(u8::is_ascii_digit)
            && name.is_char_boundary(start)
            && name.is_char_boundary(start + DUMP_TIMESTAMP_BYTES)
        {
            return Some(format(&name[start..start + DUMP_TIMESTAMP_BYTES]));
        }
    }
    // `YYYYMMDD-HHMMSS`: combine the date and time halves.
    let (date, time) = name.split_once('-')?;
    let date: String = date.chars().filter(char::is_ascii_digit).collect();
    let time: String = time.chars().filter(char::is_ascii_digit).collect();
    if date.len() >= SPLIT_DATE_DIGITS && time.len() >= SPLIT_TIME_DIGITS
    {
        let date = &date[date.len() - SPLIT_DATE_DIGITS..];
        let time = &time[..SPLIT_TIME_DIGITS];
        return Some(format(&format!("{date}{time}")));
    }
    return None;
}

/// Juiced appends to `Juiced/logs/`; placeholder files there have no extension.
/// Real logs are scanned for error/failure/exception lines so a failing
/// `Mods/<folder>` entry is visible without digging through the files.
fn collect_saints_row_juiced_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let logs = game_root.join("Juiced").join("logs");
    let files = collect_files_recursive(&logs).unwrap_or_default();
    let mut log_files: Vec<PathBuf> = files
        .into_iter()
        .filter(|path| path.extension().is_some())
        .collect();
    if log_files.is_empty()
    {
        return;
    }
    log_files.sort();
    let mut error_lines = 0usize;
    let mut evidence = Vec::new();
    for file in &log_files
    {
        let Ok(text) = read_capped(file, MAX_LOG_TAIL_BYTES) else {
            continue;
        };
        collect_juiced_errors(file, &text, &mut evidence, &mut error_lines);
    }
    FindingDraft::new(
        "content",
        "saints-row.juiced_logs",
        Severity::Info,
        &format!("{} Juiced log file(s) found", log_files.len()),
    )
    .detail(format!(
        "Newest: {} in {}",
        log_files
            .last()
            .and_then(|path| path.file_name())
            .and_then(OsStr::to_str)
            .unwrap_or("log"),
        logs.display()
    ))
    .push(findings);
    if error_lines > 0
    {
        FindingDraft::new(
            "content",
            "saints-row.juiced_log_errors",
            Severity::Warning,
            &format!("Juiced logs report {error_lines} error line(s)"),
        )
        .detail("A failing Mods/<folder> entry usually appears in these lines.")
        .evidence(evidence)
        .push(findings);
    }
}

/// Count and sample error lines from one Juiced log.
fn collect_juiced_errors(
    file: &Path,
    text: &str,
    evidence: &mut Vec<String>,
    error_lines: &mut usize,
)
{
    for line in text.lines()
    {
        let lower = line.to_ascii_lowercase();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !(lower.contains("error")
            || lower.contains("failed")
            || lower.contains("exception"))
        {
            continue;
        }
        *error_lines += 1;
        if evidence.len() < PROVIDER_SAMPLE_LIMIT
        {
            let name = file.file_name().and_then(OsStr::to_str).unwrap_or("log");
            evidence.push(format!("{name}: {}", line.trim()));
        }
    }
}

/// Record a mod's ModLoader target and the folder it owns.
fn record_modloader_target(
    target: &str,
    targets: &mut Vec<String>,
    owned: &mut BTreeSet<String>,
)
{
    targets.push(target.to_string());
    let Some(folder) = target.strip_prefix("modloader/")
    else
    {
        return;
    };
    let Some(folder) = folder.split('/').next()
    else
    {
        return;
    };
    owned.insert(folder.to_ascii_lowercase());
}

fn collect_saints_row_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    for variant in &install.variants
    {
        for executable in &variant.executables
        {
            let path = PathBuf::from(&install.root).join(executable);
            if path.is_file()
            {
                FindingDraft::new(
                    "bootstrap",
                    &format!("saints-row.{executable}"),
                    Severity::Info,
                    &format!("{executable} found"),
                )
                .detail(path.display().to_string())
                .push(&mut findings);
            }
        }
    }
    let packfiles = game_root.join("packfiles").join("pc");
    if packfiles.is_dir()
    {
        let archives = collect_files_recursive(&packfiles)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.packfiles",
            Severity::Info,
            "Packed game archives found",
        )
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; the manager does not edit VPP/xdelta archives — import loose results instead",
            packfiles.display()
        ))
        .push(&mut findings);
    }
    let remastered_cache = game_root.join("cache");
    if remastered_cache.is_dir()
    {
        let archives = collect_files_recursive(&remastered_cache)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.remastered_archives",
            Severity::Info,
            "Remastered cache archives found",
        )
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; archive edits stay manual (OpenIV is not used for Saints Row)",
            remastered_cache.display()
        ))
        .push(&mut findings);
    }
    let dumps = game_root.join("dumps");
    if let Ok(entries) = fs::read_dir(&dumps)
    {
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        if !names.is_empty()
        {
            let newest = names.last().cloned().unwrap_or_default();
            let build_id = read_text_any_encoding(&dumps.join(&newest).join("build_id.txt"));
            let build_note = if build_id.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" (game build {build_id})")
            };
            let stamp = format_dump_timestamp(&newest)
                .map(|stamp| format!(" ({stamp})"))
                .unwrap_or_default();
            FindingDraft::new(
                "content",
                "saints-row.crash_dumps",
                Severity::Info,
                &format!("{} crash dump(s) found", names.len()),
            )
            .detail(format!(
                "Newest: {newest}{stamp}{build_note} in {}; dumps are written after a crash — remove old ones, and check the last-changed mod if crashes are recent.",
                dumps.display()
            ))
            .push(&mut findings);
        }
    }
    let mods = game_root.join("mods");
    if mods.is_dir()
    {
        let folder_names: Vec<String> = fs::read_dir(&mods)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.path().is_dir())
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let juiced_core = folder_names
            .iter()
            .filter(|name| install.adapter.is_runtime_patch_folder(name))
            .count();
        FindingDraft::new(
            "content",
            "saints-row.mods",
            Severity::Info,
            "Loose mods folder found",
        )
        .detail(format!(
            "{} file(s) across {} folder(s) ({} Juiced core) under {}",
            count_files(&mods),
            folder_names.len(),
            juiced_core,
            mods.display()
        ))
        .push(&mut findings);
    }
    // Juiced is the SR2 patch that loads Mods/<folder> content.
    if install.adapter == GameAdapterId::SaintsRow2
    {
        let juiced = game_root.join("Juiced").is_dir()
            || game_root.join("JuicedPatch.exe").is_file()
            || game_root.join("JuicedSteamXDel.bat").is_file();
        if juiced
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.juiced",
                Severity::Info,
                "Juiced patch detected",
            )
            .detail("SR2 loads Mods/<folder> content through Juiced.")
            .push(&mut findings);
        }
        let unpatched_backup = game_root.join("SR2_pc.exe.bak").is_file()
            || game_root.join("sr2_pc_unpatched.exe").is_file();
        if unpatched_backup
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patched_exe_backup",
                Severity::Info,
                "Unpatched executable backup present",
            )
            .detail(
                "A patch replaced SR2_pc.exe and kept the original as SR2_pc.exe.bak / sr2_pc_unpatched.exe.",
            )
            .push(&mut findings);
        }
        let xdelta = game_root.join("patches").join("xdelta3.exe");
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if xdelta.is_file() || game_root.join("patches").is_dir()
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patch_assets",
                Severity::Info,
                "Juiced patch assets present",
            )
            .detail(
                "patches/ holds the xdelta patcher and .vcdiff data; the manager never edits the executable or applies patches itself.",
            )
            .push(&mut findings);
        }
        // The 4GB/LAA flag matters for memory-heavy mods; Juiced usually sets it.
        if let Some(laa) = super::bootstrap::pe_large_address_aware(&game_root.join("SR2_pc.exe"))
        {
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa",
                    Severity::Info,
                    "SR2_pc.exe is large-address-aware",
                )
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa_missing",
                    Severity::Warning,
                    "SR2_pc.exe is not large-address-aware",
                )
                .detail(
                    "Memory-heavy mods may crash without the 4GB patch; Juiced or a LAA patcher enables it.",
                )
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if mods.is_dir() && !juiced && count_files(&mods) > 0
        {
            FindingDraft::new(
                "content",
                "saints-row.mods_without_juiced",
                Severity::Warning,
                "Mods/ has content but the Juiced patch was not found",
            )
            .detail(
                "SR2 does not load Mods/ folders on its own; those mods will not load without Juiced.",
            )
            .push(&mut findings);
        }
        let crash_dumps = game_root.join("Juiced").join("CrashDumps");
        if let Ok(entries) = fs::read_dir(&crash_dumps)
        {
            let mut dumps: Vec<String> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|name| name.to_ascii_lowercase().ends_with(".dmp"))
                .collect();
            dumps.sort();
            if !dumps.is_empty()
            {
                let newest = dumps.last().cloned().unwrap_or_default();
                let stamp = format_dump_timestamp(&newest)
                    .map(|stamp| format!(" ({stamp})"))
                    .unwrap_or_default();
                FindingDraft::new(
                    "content",
                    "saints-row.juiced_crash_dumps",
                    Severity::Info,
                    &format!("{} Juiced crash dump(s) found", dumps.len()),
                )
                .detail(format!(
                    "Newest: {newest}{stamp} in {}; a crash shortly after installing a Mods/ folder usually points at that mod.",
                    crash_dumps.display()
                ))
                .push(&mut findings);
            }
        }
        collect_saints_row_juiced_log_findings(game_root, &mut findings);
    }
    // Legacy SR3 is 32-bit too; both launch targets benefit from the 4GB flag.
    if install.adapter == GameAdapterId::SaintsRow3
    {
        let changelist = read_capped(
            &game_root.join("changelist.txt"),
            MAX_CONTROL_FILE_BYTES,
        )
        .map(|text| text.trim().to_string())
        .unwrap_or_default();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if !changelist.is_empty() && changelist.chars().all(|character| character.is_ascii_digit())
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.changelist",
                Severity::Info,
                &format!("Steam changelist {changelist}"),
            )
            .detail("Build marker shipped beside SaintsRowTheThird.exe.")
            .push(&mut findings);
        }
        for exe in ["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"]
        {
            let path = game_root.join(exe);
            if !path.is_file()
            {
                continue;
            }
            let Some(laa) = super::bootstrap::pe_large_address_aware(&path) else {
                continue;
            };
            let id = format!(
                "saints-row.laa.{}",
                exe.trim_end_matches(".exe").to_ascii_lowercase()
            );
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Info,
                    &format!("{exe} is large-address-aware"),
                )
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Warning,
                    &format!("{exe} is not large-address-aware"),
                )
                .detail("Memory-heavy mods may crash without the 4GB patch.")
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
    }
    for proxy in ["d3d9.dll", "JuicedPatch.exe", "JuicedPatch.dll"]
    {
        if game_root.join(proxy).is_file()
        {
            FindingDraft::new(
                "bootstrap",
                &format!("saints-row.{proxy}"),
                Severity::Info,
                &format!("{proxy} present (proxy/loader)"),
            )
            .detail("Treated as a bootstrap file; the manager will not overwrite it automatically.")
            .push(&mut findings);
        }
    }
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
            game_root,
            profile: read_active_profile(game_root),
            activated_profile: None,
            findings,
            latest_journal,
            last_run,
        });
}

/// Warn when an enabled profile mod's install-root source is missing from disk
/// (deleted library, moved folder). The run would silently skip it; preflight
/// says the same at run time, this surfaces it in the health report.
fn collect_profile_source_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            // `optional` marks where a root came from, not whether a run
            // copies it; every enabled root is deployed and must be checked.
            if !root.enabled
            {
                continue;
            }
            let Ok(relative) = path_from_package_root(&root.source) else {
                continue;
            };
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(relative)
            };
            if !source.exists()
            {
                FindingDraft::new(
                    "profile",
                    "profile.missing_source",
                    Severity::Warning,
                    &format!(
                        "{}: install root `{}` source is missing",
                        config.id, root.source
                    ),
                )
                .detail(source.display().to_string())
                .fix("Re-import the package or restore its library from trash.")
                .push(findings);
            }
        }
    }
}

fn collect_gta_v_doctor(game_root: &Path, _install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    let legacy = game_root.join("GTA5.exe").is_file();
    let enhanced = game_root.join("GTA5_Enhanced.exe").is_file();
    if legacy
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.exe",
            Severity::Info,
            "GTA V (Legacy) executable found",
        )
        .detail(game_root.join("GTA5.exe").display().to_string())
        .push(&mut findings);
    }
    if enhanced
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.enhanced_exe",
            Severity::Info,
            "GTA V Enhanced executable found",
        )
        .detail(game_root.join("GTA5_Enhanced.exe").display().to_string())
        .push(&mut findings);
    }
    if !legacy && !enhanced
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.exe_missing",
            Severity::Error,
            "No GTA5.exe or GTA5_Enhanced.exe found",
        )
        .detail("Expected the GTA V executable in the selected game root.")
        .push(&mut findings);
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("BattlEye").is_dir() || game_root.join("GTA5_BE.exe").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.battleye",
            Severity::Info,
            "BattlEye anti-cheat is installed",
        )
        .detail(
            "Script and ASI mods are for single-player use; joining GTA Online with mods \
             enabled risks an account ban.",
        )
        .push(&mut findings);
    }
    if game_root.join("GTAVLauncher.exe").is_file()
    {
        FindingDraft::new(
            "launch",
            "gta-v.launcher",
            Severity::Info,
            "GTAVLauncher.exe present",
        )
        .detail("The Social Club launcher; PlayGTAV.exe/GTA5.exe are used for direct launches.")
        .push(&mut findings);
    }
    let asi_loader = ["dinput8.dll", "version.dll"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_file());
    match asi_loader
    {
        Some(path) => {
            FindingDraft::new(
                "bootstrap",
                "gta-v.asi_loader",
                Severity::Info,
                "ASI loader found",
            )
            .detail(path.display().to_string())
            .push(&mut findings);
        }
        None => {
            // A loader that is imported but not materialized is a different
            // problem from one that was never imported; name the provider.
            let providers = library_bootstrap_providers(game_root, &["dinput8.dll", "version.dll"]);
            let detail = if providers.is_empty() {
                "ScriptHookV and .asi mods will not load without a proxy loader.".to_string()
            } else {
                format!(
                    "ScriptHookV and .asi mods will not load without a proxy loader. {}",
                    provider_hint(game_root, &providers)
                )
            };
            FindingDraft::new(
                "bootstrap",
                "gta-v.asi_loader_missing",
                Severity::Warning,
                "No dinput8.dll or version.dll ASI loader found",
            )
            .detail(detail)
            .push(&mut findings);
        }
    }
    if game_root.join("ScriptHookV.dll").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.scripthookv",
            Severity::Info,
            "ScriptHookV.dll found",
        )
        .detail(game_root.join("ScriptHookV.dll").display().to_string())
        .push(&mut findings);
    }
    else
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHookV.dll"]);
        let detail = if providers.is_empty() {
            ".asi mods need ScriptHookV; install it beside GTA5.exe.".to_string()
        } else {
            format!(
                ".asi mods need ScriptHookV beside GTA5.exe. {}",
                provider_hint(game_root, &providers)
            )
        };
        FindingDraft::new(
            "bootstrap",
            "gta-v.scripthookv_missing",
            Severity::Warning,
            "ScriptHookV.dll is missing",
        )
        .detail(detail)
        .push(&mut findings);
    }
    let script_files = collect_files_recursive(&game_root.join("scripts")).unwrap_or_default();
    if !script_files.is_empty()
    {
        FindingDraft::new(
            "scripts",
            "gta-v.scripts.inventory",
            Severity::Info,
            &format!("{} file(s) under scripts/", script_files.len()),
        )
        .detail(game_root.join("scripts").display().to_string())
        .push(&mut findings);
    }
    let net_scripts = script_files
        .iter()
        .filter(|path| {
            path.to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".net.dll")
        })
        .count();
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if net_scripts > 0 && !game_root.join("ScriptHookVDotNet.asi").is_file()
    {
        FindingDraft::new(
            "scripts",
            "gta-v.scripts.missing_dotnet_loader",
            Severity::Warning,
            &format!(
                "{net_scripts} ScriptHookVDotNet script(s) present but ScriptHookVDotNet.asi is missing"
            ),
        )
        .detail("`.net.dll` scripts load only through ScriptHookVDotNet; without it they never run.")
        .evidence(vec![game_root.join("scripts").display().to_string()])
        .fix("Install ScriptHookVDotNet.asi in the game root (it also needs ScriptHookV).")
        .push(&mut findings);
    }
    if game_root.join("mods").is_dir()
    {
        let mods_update_rpf = game_root.join("mods").join("update").join("update.rpf");
        FindingDraft::new(
            "layout",
            "gta-v.mods_folder",
            Severity::Info,
            "mods/ folder present",
        )
        .detail(if mods_update_rpf.is_file()
        {
            "OpenIV mods folder is active (mods/update/update.rpf); the game loads it over update/."
                .to_string()
        } else {
            "No mods/update/update.rpf; the mods folder is not redirecting update.rpf.".to_string()
        })
        .push(&mut findings);
    }
    if game_root.join("update").is_dir()
    {
        FindingDraft::new(
            "layout",
            "gta-v.update_overlay",
            Severity::Info,
            "update/ overlay present",
        )
        .detail(game_root.join("update").display().to_string())
        .push(&mut findings);
    }
    if game_root.join("x64").is_dir()
    {
        FindingDraft::new(
            "layout",
            "gta-v.x64",
            Severity::Info,
            "x64/ data folder present",
        )
        .detail(game_root.join("x64").display().to_string())
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "layout",
            "gta-v.x64_missing",
            Severity::Warning,
            "x64/ data folder is missing",
        )
        .detail("A normal GTA V install has an x64/ folder beside the executable.")
        .push(&mut findings);
    }
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    let script_hook_logs: Vec<&str> = GameAdapterId::GtaV
        .runtime_log_files()
        .iter()
        .map(|log| log.path)
        .collect();
    collect_scripthook_log_findings(game_root, &script_hook_logs, "gta-v", &mut findings);
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
            game_root,
            profile: read_active_profile(game_root),
            activated_profile: None,
            findings,
            latest_journal,
            last_run,
        });
}

fn collect_gta_iv_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    let exe = game_root.join("GTAIV.exe");
    if exe.is_file()
    {
        let bytes = fs::metadata(&exe).map(|meta| meta.len()).unwrap_or(0);
        FindingDraft::new(
            "bootstrap",
            "gta-iv.exe",
            Severity::Info,
            "GTA IV executable found",
        )
        .detail(format!("{} ({} bytes)", exe.display(), bytes))
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.exe_missing",
            Severity::Error,
            "GTAIV.exe is missing",
        )
        .detail("Expected GTAIV.exe in the selected game root.")
        .push(&mut findings);
    }
    let update_marker = fs::read_to_string(game_root.join("update").join("update.txt"))
        .unwrap_or_default();
    if update_marker.to_ascii_lowercase().contains("complete edition")
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.complete_edition",
            Severity::Info,
            "GTA IV Complete Edition detected",
        )
        .detail("update/update.txt reports Complete Edition.")
        .push(&mut findings);
    }
    let fusion = game_root
        .join("plugins")
        .join("GTAIV.EFLC.FusionFix.asi");
    if fusion.is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.fusionfix",
            Severity::Info,
            "GTAIV.EFLC.FusionFix is installed",
        )
        .detail(fusion.display().to_string())
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.fusionfix_missing",
            Severity::Warning,
            "GTAIV.EFLC.FusionFix is not installed",
        )
        .detail("Modern CE modding and the update/ overlay normally depend on FusionFix.")
        .push(&mut findings);
    }
    let loader = ["dinput8.dll", "dsound.dll"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_file());
    match loader
    {
        Some(path) => {
            FindingDraft::new(
                "bootstrap",
                "gta-iv.asi_loader",
                Severity::Info,
                "ASI loader found",
            )
            .detail(path.display().to_string())
            .push(&mut findings);
        }
        None => {
            let providers = library_bootstrap_providers(game_root, &["dinput8.dll", "dsound.dll"]);
            let detail = if providers.is_empty() {
                "ASI plugins under plugins/ will not load without one.".to_string()
            } else {
                format!(
                    "ASI plugins under plugins/ will not load without one. {}",
                    provider_hint(game_root, &providers)
                )
            };
            FindingDraft::new(
                "bootstrap",
                "gta-iv.asi_loader_missing",
                Severity::Warning,
                "No dinput8.dll or dsound.dll ASI loader found",
            )
            .detail(detail)
            .push(&mut findings);
        }
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("dinput8.dll").is_file() && game_root.join("dsound.dll").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.asi_loader_duplicate",
            Severity::Warning,
            "Two ASI loaders are present (dinput8.dll and dsound.dll)",
        )
        .detail(
            "Different proxy loaders can load the same plugins twice, causing duplicate \
             script execution. Keep only the loader your setup needs.",
        )
        .push(&mut findings);
    }
    let dxvk = ["d3d9.dll", "vulkan.dll"]
        .into_iter()
        .filter(|name| game_root.join(name).is_file())
        .count();
    FindingDraft::new(
        "graphics",
        "gta-iv.dxvk",
        Severity::Info,
        "DXVK proxy files",
    )
    .detail(format!("{dxvk} of 2 present (d3d9.dll, vulkan.dll)"))
    .push(&mut findings);
    let episodes = install
        .variants
        .iter()
        .flat_map(|variant| variant.episodes.iter())
        .cloned()
        .collect::<Vec<_>>();
    if !episodes.is_empty()
    {
        FindingDraft::new(
            "layout",
            "gta-iv.episodes",
            Severity::Info,
            "Episode data present",
        )
        .detail(episodes.join(", "))
        .push(&mut findings);
    }
    FindingDraft::new(
        "layout",
        "gta-iv.plugins",
        Severity::Info,
        "plugins/ inventory",
    )
    .detail(format!(
        "{} file(s)",
        count_files(&game_root.join("plugins"))
    ))
    .push(&mut findings);
    let command_line = fs::read_to_string(game_root.join("commandline.txt")).unwrap_or_default();
    if !command_line.trim().is_empty()
    {
        FindingDraft::new(
            "launch",
            "gta-iv.commandline",
            Severity::Info,
            "commandline.txt is present",
        )
        .detail(command_line.trim().to_string())
        .push(&mut findings);
    }
    collect_library_findings(game_root, &mut findings);
    collect_gta_iv_script_findings(game_root, &mut findings);
    collect_gta_iv_log_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
            game_root,
            profile: read_active_profile(game_root),
            activated_profile: None,
            findings,
            latest_journal,
            last_run,
        });
}

fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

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

/// A failed import can leave `library/<id>` with no `import.json` and no mod
/// config (the real GTA V encrypted-package attempt did). Nothing can deploy
/// it and no command lists it, so doctor names it for cleanup.
fn report_unreferenced_library_folders(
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
        &format!(
            "{} library folder(s) have no import manifest or mod config",
            incomplete.len()
        ),
    )
    .detail("A failed import can leave content here; nothing deploys it. Re-import the package to use it, or remove the folder.")
    .evidence(incomplete.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}

/// Name the profiles and mod configs that do not parse (`unreadable` holds
/// the mod configs the library pass found). Each breaks every command that
/// reads it, and doctor's own passes skipped them without a word.
fn report_unreadable_state_files(game_root: &Path, mut unreadable: Vec<String>, findings: &mut Vec<Finding>)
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
        &format!("{} profile or mod config file(s) cannot be read", unreadable.len()),
    )
    .detail("A file that does not parse breaks every command that reads it.")
    .fix("Restore it with `trash list` / `backup list`, or repair the JSON by hand.")
    .evidence(unreadable.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}

/// Report GTA IV script content: the `scripts/` inventory, and ScriptHook /
/// ScriptHookDotNet loaders that the scripts need but that are absent (those
/// scripts then silently never run).
fn collect_gta_iv_script_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let scripts = game_root.join("scripts");
    let script_files = collect_files_recursive(&scripts).unwrap_or_default();
    if script_files.is_empty()
    {
        return;
    }
    FindingDraft::new(
        "scripts",
        "gta-iv.scripts.inventory",
        Severity::Info,
        &format!("{} file(s) under scripts/", script_files.len()),
    )
    .detail(scripts.display().to_string())
    .push(findings);

    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            game_root.join(name).is_file()
                || game_root
                    .join("plugins")
                    .join(name)
                    .is_file()
        })
    };
    let net_scripts = script_files
        .iter()
        .filter(|path| {
            path.to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".net.dll")
        })
        .count();
    if net_scripts == 0
    {
        return;
    }
    if !loader_present(&["ScriptHookDotNet.asi"])
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHookDotNet.asi"]);
        let base = "`.net.dll` scripts load only through ScriptHookDotNet; without it they never run.";
        let detail = if providers.is_empty()
        {
            base.to_string()
        }
        else
        {
            let hint = provider_hint(game_root, &providers);
            let mut detail = base.to_string();
            detail.push(' ');
            detail.push_str(&hint);
            detail
        };
        FindingDraft::new(
            "scripts",
            "gta-iv.scripts.missing_dotnet_loader",
            Severity::Warning,
            &format!(
                "{net_scripts} ScriptHookDotNet script(s) present but ScriptHookDotNet.asi is missing"
            ),
        )
        .detail(detail)
        .evidence(vec![scripts.display().to_string()])
        .fix("Install ScriptHookDotNet.asi under plugins/ (it also needs ScriptHook.dll).")
        .push(findings);
    }
    if !loader_present(&["ScriptHook.dll"])
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHook.dll"]);
        let base = "ScriptHookDotNet depends on the ScriptHook.dll native loader.";
        let detail = if providers.is_empty()
        {
            base.to_string()
        }
        else
        {
            let hint = provider_hint(game_root, &providers);
            let mut detail = base.to_string();
            detail.push(' ');
            detail.push_str(&hint);
            detail
        };
        FindingDraft::new(
            "scripts",
            "gta-iv.scripts.missing_scripthook",
            Severity::Warning,
            "ScriptHook.dll is missing; ScriptHookDotNet scripts will not load",
        )
        .detail(detail)
        .fix("Place ScriptHook.dll in the game root or plugins/.")
        .push(findings);
    }
}

fn collect_gta_iv_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let names: Vec<&str> = GameAdapterId::GtaIv
        .runtime_log_files()
        .iter()
        .map(|log| log.path)
        .collect();
    collect_scripthook_log_findings(game_root, &names, "gta-iv", findings);
}

/// Report script-loader logs: presence is informational, error/exception lines
/// are warnings with the offending lines as evidence.
fn collect_scripthook_log_findings(
    game_root: &Path,
    names: &[&str],
    id_prefix: &str,
    findings: &mut Vec<Finding>,
)
{
    let summary = collect_scripthook_log_summary(game_root, names);
    for file in &summary.files
    {
        FindingDraft::new(
            "scripts",
            &format!(
                "{id_prefix}.log.{}",
                file.name.trim_end_matches(".log").to_ascii_lowercase()
            ),
            Severity::Info,
            &format!("{} present", file.name),
        )
        .detail(format!("{} line(s), {} bytes", file.lines, file.bytes))
        .push(findings);
    }
    if summary.error_lines > 0
    {
        FindingDraft::new(
            "scripts",
            &format!("{id_prefix}.log.errors"),
            Severity::Warning,
            &format!(
                "Script logs report {} error/exception line(s)",
                summary.error_lines
            ),
        )
        .detail(
            "A failing script usually crashes the game without an in-game message; the quoted \
             lines name the script to fix or remove.",
        )
        .evidence(summary.evidence)
        .fix("Fix or remove the named script under scripts/, then relaunch.")
        .push(findings);
    }
}

/// Report `winners` overrides that stop a destination from being copied (two
/// patterns naming different providers of it), which preflight blocks at run
/// time, and patterns that decide nothing (their mod provides none of the files
/// they match, so those go by load order), which are likely stale or mistyped.
fn collect_winner_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let fix = "Clear or correct the winner (`profile-unwinner`, or the Play panel's Per-file winners).";
    if let Ok(problems) = super::compat::winner_override_problems(game_root, &profile)
    {
        for (index, problem) in problems.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.{index}"),
                Severity::Error,
                &problem,
            )
            .detail(format!(
                "Per-file winners in profile `{profile}` decide which of a destination's \
                 providers copies it; two patterns naming different providers copy nothing."
            ))
            .fix(fix)
            .push(findings);
        }
    }
    if let Ok(idle) = super::compat::idle_winner_rules(game_root, &profile)
    {
        for (index, rule) in idle.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.idle.{index}"),
                Severity::Warning,
                &rule,
            )
            .detail(format!(
                "A winner decides only among a destination's providers; this pattern in \
                 profile `{profile}` names a mod that provides none of its files."
            ))
            .fix(fix)
            .push(findings);
        }
    }
}

/// Report `step_choices` decisions that no longer match profile content; the
/// decision then does nothing and the shared target silently looks resolved.
fn collect_step_choice_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let Ok(problems) = super::compat::stale_step_choices(game_root, &profile) else {
        return;
    };
    for (index, problem) in problems.into_iter().enumerate()
    {
        FindingDraft::new(
            "step-choices",
            &format!("step_choices.{index}"),
            Severity::Warning,
            &problem,
        )
        .detail(format!(
            "External-tool decisions in profile `{profile}` record which mod's package to apply for a              shared game file; a decision that no longer matches a shared target does nothing."
        ))
        .fix("Re-record it with `step-choice`, or clear it with `step-unchoice`.")
        .push(findings);
    }
}

/// Report catalog dependencies that are expected but absent. Optional entries
/// stay silent so a disabled optional mod does not turn into a warning.
fn collect_dependency_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    for status in super::dependencies::collect_dependency_status(game_root)
    {
        if status.found || status.optional
        {
            continue;
        }
        let mut detail = "Listed in the dependency catalog and not detected in this install.".to_string();
        if !status.required_by.is_empty()
        {
            detail = format!("Required by: {}", status.required_by.join(", "));
        }
        let mut draft = FindingDraft::new(
            "dependencies",
            &format!("dependency.{}.missing", status.id),
            Severity::Info,
            &format!("{} is not installed", status.name),
        )
        .detail(detail);
        if status.has_source
        {
            draft = draft.fix(format!(
                "Fetch it explicitly with `fetch {} --yes`",
                status.id
            ));
        }
        draft.push(findings);
    }
}

/// Report a profile whose launch target cannot resolve (unknown variant or a
/// launcher that is not under the install). `prepare-run` refuses these before
/// copying anything; doctor surfaces them before the user tries to play.
fn collect_launch_target_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    if discover_install_at(runtime_root).is_none()
    {
        return;
    }
    let profile = read_active_profile(game_root);
    let (Ok(profile_variant), Ok(profile_launcher)) = (
        profile_variant(game_root, &profile),
        profile_launch_executable(game_root, &profile),
    ) else {
        return;
    };
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or(profile_variant);
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(profile_launcher);
    match game_executable_path_for_launch(runtime_root, variant.as_deref(), launcher.as_deref())
    {
        Ok(Some(_)) => {}
        Ok(None) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target has no executable",
            )
            .detail(format!(
                "variant: {}; launcher: {}",
                variant.as_deref().unwrap_or("(install default)"),
                launcher.as_deref().unwrap_or("(variant default)")
            ))
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
        Err(err) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target cannot be resolved",
            )
            .detail(err.to_string())
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
    }
}

fn collect_infrastructure_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let items = inspect_infrastructure(runtime_root);
    let has_exe = items.iter().any(|item| {
        item.present && (item.relative == "gta-sa.exe" || item.relative == "gta_sa.exe")
    });
    if !has_exe
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.exe_missing",
            Severity::Error,
            "No GTA SA executable found",
        )
        .detail("Expected gta_sa.exe or gta-sa.exe in the tree the profile launches.")
        .fix("Restore the clean 1.0 US executable (or Steam-verify/re-downgrade).")
        .push(findings);
    }
    // The ASI loader is matched by its label: the installed loader file names it.
    for (key, severity, title) in [
        ("modloader.asi", Severity::Error, "ModLoader ASI is missing"),
        ("modloader", Severity::Error, "ModLoader folder is missing"),
        ("CLEO.asi", Severity::Warning, "CLEO ASI is missing"),
        ("CLEO", Severity::Warning, "CLEO folder is missing"),
        (ASI_LOADER_LABEL, Severity::Warning, "No ASI loader is installed"),
    ]
    {
        let Some(item) = items.iter().find(|item| item.relative == key || item.label == key) else {
            continue;
        };
        if item.present
        {
            continue;
        }
        let relative = item.relative.as_str();
        let wanted = infrastructure_provider_files(item);
        let providers = library_bootstrap_providers(game_root, &wanted);
        let mut detail = infrastructure_requirement(item);
        if !providers.is_empty()
        {
            detail = format!("{detail} {}", provider_hint(game_root, &providers));
        }
        FindingDraft::new("bootstrap", &format!("bootstrap.{relative}.missing"), severity, title)
            .detail(detail)
            .evidence(vec![runtime_root.join(relative).display().to_string()])
            .push(findings);
    }
    for item in items.iter().skip(BUILTIN_INFRASTRUCTURE_CHECKS).filter(|item| !item.present)
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.extra_check_missing",
            Severity::Info,
            &format!("Configured infrastructure check missing: {}", item.label),
        )
        .detail(format!("Configured path is absent: {}", item.relative))
        .push(findings);
    }
}

fn collect_version_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(exe) = ["gta_sa.exe", "gta-sa.exe"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.exists())
    else
    {
        return;
    };
    let version = detect_game_version(&exe);
    if !version.is_cleo_supported()
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.exe_version",
            Severity::Error,
            "Executable version is not CLEO-compatible",
        )
        .detail(format!("{} detected as {version}.", exe.display()))
        .fix("Use the clean 1.0 US executable; do not Steam-verify over the downgrade.")
        .push(findings);
        return;
    }
    FindingDraft::new(
        "bootstrap",
        "bootstrap.exe_version",
        Severity::Info,
        &format!("Executable version: {version}"),
    )
    .detail(format!("{}", exe.display()))
    .push(findings);
}

fn collect_cleo_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let runtime = detect_cleo_runtime(game_root);
    if runtime == CleoRuntime::Absent
    {
        FindingDraft::new(
            "cleo",
            "cleo.runtime_missing",
            Severity::Warning,
            "CLEO runtime is not installed",
        )
        .detail("CLEO.asi/CLEO are required by many installed mods.")
        .push(findings);
        return;
    }
    let diagnostics = collect_cleo_diagnostics(game_root);
    // The default blacklist names CLEO5-superseded legacy modules; CLEO4 installs
    // legitimately keep those plugins (e.g. CLEO+ dependencies), so only apply it
    // when the detected runtime is CLEO5.
    if runtime == CleoRuntime::Cleo5
    {
        for plugin in &diagnostics.blacklisted_plugins
        {
            FindingDraft::new(
                "cleo",
                "cleo.blacklisted_plugin",
                Severity::Warning,
                &format!("CLEO plugin is blacklisted: {plugin}"),
            )
            .detail("The plugin is present but CLEO will not load it.")
            .push(findings);
        }
    }
    for conflict in &diagnostics.fxt_conflicts
    {
        FindingDraft::new(
            "cleo",
            "cleo.fxt_conflict",
            Severity::Warning,
            &format!("CLEO text key is defined more than once: {}", conflict.key),
        )
        .detail(format!("Files: {}", conflict.files.join(", ")))
        .push(findings);
    }
    for issue in &diagnostics.script_issues
    {
        let severity = if issue.missing_plugins.is_empty()
        {
            Severity::Info
        }
        else
        {
            Severity::Warning
        };
        FindingDraft::new(
            "cleo",
            "cleo.script_issue",
            severity,
            &format!("CLEO script issue: {}", issue.script),
        )
        .detail(format!(
            "missing plugins: {}; capabilities: {}",
            issue.missing_plugins.join(", "),
            issue.capabilities.join(", ")
        ))
        .push(findings);
    }
}

fn collect_modloader_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(summary) = read_modloader_log(game_root) else {
        return;
    };
    if let Some(version) = &summary.version
    {
        FindingDraft::new(
            "modloader",
            "modloader.version",
            Severity::Info,
            &format!("ModLoader version: {version}"),
        )
        .detail("Read from the current modloader.log banner.")
        .push(findings);
    }
    for line in summary
        .errors
        .iter()
        .chain(summary.warnings.iter())
        .take(LOG_FINDING_LIMIT)
    {
        let classification = classify_log_line(
            line,
            if summary.errors.contains(line)
            {
                LogLineRole::Error
            }
            else
            {
                LogLineRole::Warning
            },
        );
        FindingDraft::new(
            "modloader",
            "modloader.log",
            classification.severity,
            classification.title,
        )
        .detail(line.clone())
        .suppressed(classification.suppressed)
        .push(findings);
    }
    if summary.truncated
    {
        FindingDraft::new(
            "modloader",
            "modloader.log_truncated",
            Severity::Info,
            "ModLoader log has more warnings/errors than shown",
        )
        .detail("The doctor caps retained log lines; inspect modloader.log for the rest.")
        .push(findings);
    }
}

struct LogClassification
{
    severity: Severity,
    suppressed: bool,
    title: &'static str,
}

/// Whether a ModLoader log line came from the error channel.
#[derive(Clone, Copy)]
enum LogLineRole
{
    Error,
    Warning,
}

impl LogLineRole
{
    fn is_error(self) -> bool
    {
        return matches!(self, LogLineRole::Error);
    }
}

fn classify_log_line(line: &str, role: LogLineRole) -> LogClassification
{
    let is_error = role.is_error();
    let lower = line.to_ascii_lowercase();
    if lower.contains("gta3.std.dmaudio")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader DMAudio plugin is for GTA III/Vice City",
        };
    }
    if lower.contains("no handler or callme for file")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && [".wav", ".earshot", ".txt", ".ini", ".png", ".url"]
            .iter()
            .any(|extension| lower.contains(extension))
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader does not handle this asset type",
        };
    }
    if lower.contains("handler \"<none>\"")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader found an asset with no handler",
        };
    }
    if lower.contains("simplelimitadjuster_imgfiles")
    {
        return LogClassification {
            severity: Severity::Warning,
            suppressed: false,
            title: "RoSA image-limit ASI failed to load",
        };
    }
    return LogClassification {
        severity: if is_error { Severity::Error } else { Severity::Warning },
        suppressed: false,
        title: if is_error {
            "ModLoader reported an error"
        } else {
            "ModLoader reported a warning"
        },
    };
}

fn collect_modloader_ini_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
) -> Option<String>
{
    let ini_path = runtime_root.join("modloader").join("modloader.ini");
    let text = read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
    let Some(text) = text else {
        if runtime_root.join("modloader.asi").exists()
        {
            FindingDraft::new(
                "modloader",
                "modloader.ini_missing",
                Severity::Warning,
                "modloader.ini is missing",
            )
            .detail("ModLoader is installed but has no configuration file.")
            .push(findings);
        }
        return None;
    };
    let active = modloader_active_profile(&text);
    let manager_profile = read_active_profile(game_root);
    let managed = modloader_managed_profile_name(&manager_profile);
    let has_managed_section = text.contains(&format!("[Profiles.{managed}.Priority]"));
    // Any profile this manager owns (`SAMM_*`) left active is a mismatch worth
    // reporting, even when the intended profile was never materialized: the
    // game would load a managed tree the manager is not driving.
    let foreign_managed = active.starts_with("SAMM_");
    let differs = !active.eq_ignore_ascii_case(&managed);
    let manager_tree_involved = has_managed_section || foreign_managed;
    if differs && manager_tree_involved
    {
        let pending = if has_managed_section
        {
            ""
        }
        else
        {
            " The managed profile has not been materialized yet."
        };
        let title = if has_managed_section
        {
            "Managed ModLoader profile is present but not active"
        }
        else
        {
            "Another managed ModLoader profile is active"
        };
        FindingDraft::new(
            "activation",
            "activation.managed_profile_inactive",
            Severity::Warning,
            title,
        )
        .detail(format!(
            "modloader.ini activates `{active}`, while the manager profile is `{managed}`.{pending}"
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix("Launch with `-modprof SAMM_<profile>` or run `prepare-run --activate`.")
        .push(findings);
    }
    // The game runs the manager profile's ModLoader profile (`-modprof`). Read
    // the ini the profile actually launches (the environment's copy when one is
    // active), not the untouched install's.
    let priorities = crate::planning::parse_modloader_priorities_for(
        &text,
        if has_managed_section
        {
            &managed
        }
        else
        {
            &active
        },
    );
    let proper = priorities.by_folder.get("proper fixes");
    let rosa = priorities.by_folder.get("rosa project evolved");
    if let (Some(proper), Some(rosa)) = (proper, rosa)
        && proper <= rosa
    {
        FindingDraft::new(
            "compatibility",
            "compatibility.proper_fixes_priority",
            Severity::Error,
            "Proper Fixes priority is not above RoSA",
        )
        .detail(format!(
            "Proper Fixes = {proper}, RoSA Project Evolved = {rosa}; the RoSA-adapted Proper Fixes must load after RoSA."
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix("Raise the Proper Fixes folder priority above RoSA Project Evolved.")
        .push(findings);
    }
    // A priority entry can outlive a disabled mod's folder; only a deployed
    // folder means ModLoader may actually load Storyline Improvement.
    let storyline_present = fs::read_dir(runtime_root.join("modloader"))
        .ok()
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("100_storyline_improvement")
            })
        });
    if storyline_present
    {
        FindingDraft::new(
            "modloader",
            "modloader.storyline_present",
            Severity::Info,
            "Storyline Improvement folder is present",
        )
        .detail("Confirm it is intentional for this profile; it is ignored when listed under IgnoreMods.")
        .push(findings);
    }
    return Some(active);
}

struct RunFindings
{
    latest_journal: Option<String>,
    last_run: Option<RunOutcome>,
}

fn collect_run_findings(
    game_root: &Path,
    findings: &mut Vec<Finding>,
) -> RunFindings
{
    let state = state_directory(game_root);
    if let Ok(Some(lock)) = interrupted_install(game_root)
    {
        FindingDraft::new(
            "install",
            "install.interrupted",
            Severity::Error,
            "An install was interrupted",
        )
        .detail(format!("Transaction {} left an install lock.", lock.txid))
        .evidence(vec![lock.journal.display().to_string()])
        .fix("Run `recover` to roll it back.")
        .push(findings);
    }
    let journal = latest_journal(&state.join("journals"));
    let Some(journal) = journal else {
        return RunFindings { latest_journal: None, last_run: None };
    };
    let journal_text = journal.display().to_string();
    let outcome = read_run_outcome_for_journal(&state, &journal);
    // Rollback marks a journal it finished: that run is out of the game folder,
    // whether or not it was ever launched.
    let cleaned_up = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
        .is_ok_and(|content| crate::planning::is_journal_already_rolled_back(&content));
    match &outcome
    {
        Some(outcome) if outcome.result == RUN_RESULT_SUCCESS =>
        {
            FindingDraft::new(
                "run",
                "run.last_success",
                Severity::Info,
                "Last run exited successfully",
            )
            .detail(format!("{} ({} ms)", outcome.txid, outcome.duration_ms.unwrap_or(0)))
            .push(findings);
        }
        Some(outcome) =>
        {
            let severity = if outcome.result == RUN_RESULT_LAUNCH_FAILED
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            };
            FindingDraft::new("run", "run.last_failed", severity, "Last run failed")
                .detail(format!(
                    "{} result={} exit={:?}",
                    outcome.txid, outcome.result, outcome.exit_code
                ))
                .evidence(vec![journal_text.clone()])
                .fix(if cleaned_up
                {
                    "Run `last-run` for log tails; the run is already cleaned up."
                }
                else
                {
                    "Run `last-run` for log tails, then `cleanup-run` to restore the pre-run state."
                })
                .push(findings);
        }
        None if cleaned_up => {}
        None =>
        {
            let prepared = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
                .ok()
                .and_then(|text| {
                    text.lines().find_map(|line| {
                        line.strip_prefix("created_unix=")
                            .and_then(|value| value.trim().parse::<u64>().ok())
                    })
                })
                .map(|created| format!(" (prepared {})", human_datetime(created)))
                .unwrap_or_default();
            FindingDraft::new(
                "run",
                "run.pending_cleanup",
                Severity::Info,
                "A materialized run is pending cleanup",
            )
            .detail(format!(
                "The journal has no recorded launch outcome{prepared}."
            ))
            .evidence(vec![journal_text.clone()])
            .fix("Clean up with `cleanup-run <journal>` when finished playing.")
            .push(findings);
        }
    }
    return RunFindings { latest_journal: Some(journal_text), last_run: outcome };
}

/// The newest journal of a run. Manual edits (a ModLoader prune, a priority
/// apply) and other journaled changes write journals too; none of them is a
/// run to clean up, and taking one for the last run would hide the real one.
fn latest_journal(directory: &Path) -> Option<PathBuf>
{
    let entries = fs::read_dir(directory).ok()?;
    return entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(OsStr::to_str) == Some("journal"))
        .filter(|path| crate::planning::is_run_journal(path))
        .max_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok());
}

/// ModLoader caps its log at 5 MiB; read above that so the tail is never cut
/// simply because the file is larger than a control manifest.
const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;

fn print_tail(path: &Path, label: &str, count: usize)
{
    // ModLoader writes folder names in the system code page, so a log that is
    // valid on disk can still fail a strict UTF-8 read.
    let Ok((text, _encoding)) = read_text_any_encoding_capped(path, MAX_LOG_TAIL_BYTES) else {
        println!("{label}: (missing or unreadable)");
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    println!("--- {label} tail ---");
    for line in &lines[start..]
    {
        println!("{line}");
    }
}

struct FindingDraft
{
    category: String,
    id: String,
    severity: Severity,
    title: String,
    detail: String,
    evidence: Vec<String>,
    suppressed: bool,
    suggested_fix: Option<String>,
}
/// ModLoader folders (lowercased) a permanent install still in place wrote.
/// Such an install keeps no mod config, but its journal records every file it
/// wrote, and uninstalling it removes them: the manager manages the folder.
fn installed_modloader_folders(game_root: &Path, modloader: &Path) -> BTreeSet<String>
{
    let state = state_directory(game_root);
    let prefix = format!(
        "{}/",
        modloader.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    );
    let mut folders = BTreeSet::new();
    for txid in super::gc::permanent_installs_still_applied(game_root, &state)
    {
        let journal = state.join("journals").join(format!("{txid}.journal"));
        let Ok(text) = fs::read_to_string(&journal) else {
            continue;
        };
        for line in text.lines()
        {
            let Some(record) = line.strip_prefix("new=").or_else(|| line.strip_prefix("backup=")) else {
                continue;
            };
            let destination = unescape_value(record.split('|').next().unwrap_or_default())
                .replace('\\', "/")
                .to_lowercase();
            if let Some((folder, _)) = destination.strip_prefix(&prefix).and_then(|rest| rest.split_once('/'))
            {
                folders.insert(folder.to_string());
            }
        }
    }
    return folders;
}

impl FindingDraft
{
    fn detail(mut self, detail: impl Into<String>) -> Self
    {
        self.detail = detail.into();
        return self;
    }

    fn evidence(mut self, evidence: Vec<String>) -> Self
    {
        self.evidence = evidence;
        return self;
    }

    fn suppressed(mut self, suppressed: bool) -> Self
    {
        self.suppressed = suppressed;
        return self;
    }

    fn fix(mut self, fix: impl Into<String>) -> Self
    {
        self.suggested_fix = Some(fix.into());
        return self;
    }

    fn new(category: &str, id: &str, severity: Severity, title: &str) -> Self
    {
        return Self {
            category: category.to_string(),
            id: id.to_string(),
            severity,
            title: title.to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suppressed: false,
            suggested_fix: None,
        };
    }

    fn push(self, findings: &mut Vec<Finding>)
    {
        findings.push(Finding {
            id: self.id,
            severity: self.severity,
            category: self.category,
            title: self.title,
            detail: self.detail,
            evidence: self.evidence,
            suppressed: self.suppressed,
            suggested_fix: self.suggested_fix,
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the report under judgment is what these name.
    const WAIT_ATTEMPTS: usize = 50;
    const WAIT_POLL_MS: u64 = 20;
    const SAMPLE_BYTES: u64 = 2;
    const SAMPLE_FILE_COUNT: usize = 2;
    const SAMPLE_LOAD_ORDER: i32 = 100;

    /// Windows temp cleanup can lose a race with a scanner or indexer that
    /// still holds a newly written fixture. Retry briefly rather than turning a
    /// passing check into a failed test at teardown.
    fn remove_fixture(root: &Path)
    {
        for _ in 0..WAIT_ATTEMPTS
        {
            match fs::remove_dir_all(root)
            {
                Ok(()) => return,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(WAIT_POLL_MS)),
            }
        }
        fs::remove_dir_all(root).fixture("remove fixture");
    }

    #[test]
    fn doctor_reports_version_history_with_missing_snapshots()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-versions-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let versions = state_directory(&root)
            .join("library")
            .join("m")
            .join("versions");
        fs::create_dir_all(&versions).fixture("versions");
        fs::write(
            versions.join("index.json"),
            r#"{"version":1,"mod_id":"m","entries":[{"key":"gone","captured_unix":1,"reason":"pre-import","files":1,"bytes":1}]}"#,
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_version_history_findings(&root, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "updates.version-history-damaged");
        assert!(
            findings[0]
                .evidence
                .iter()
                .any(|line| line == "m: gone"),
            "{:?}",
            findings[0].evidence
        );
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_missing_linked_artifacts()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-artifacts-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let set = super::super::save_sets::save_sets_root(&root).join("main");
        fs::create_dir_all(&set).fixture("set dir");
        let missing = root.join("input-recording.json");
        fs::write(
            set.join("index.json"),
            serde_json::json!({
                "version": 1,
                "name": "main",
                "active": "rev1",
                "revisions": [{
                    "id": "rev1",
                    "captured_unix": 1,
                    "reason": "test",
                    "source": "live",
                    "roots": [],
                    "file_count": 0,
                    "total_bytes": 0,
                    "linked_artifacts": [{
                        "provider": "input-lab",
                        "format": "events",
                        "path": missing.display().to_string(),
                        "sha256": "sha256:test"
                    }]
                }]
            })
            .to_string(),
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_save_set_findings(&root, &mut findings);
        let artifact = findings
            .iter()
            .find(|finding| finding.id == "saves.linked-artifact-missing")
            .fixture("artifact finding");
        assert!(artifact.evidence[0].contains("input-recording.json"));
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_a_bound_machine_state_save_set()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-bound-set-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile
            .extra
            .insert("save_set".to_string(), serde_json::json!("main"));
        write_profile_json(&root, &profile).fixture("profile");
        let set = super::super::save_sets::save_sets_root(&root).join("main");
        fs::create_dir_all(&set).fixture("set dir");
        let index = |provider: &str| {
            serde_json::json!({
                "version": 1,
                "name": "main",
                "active": "rev1",
                "revisions": [{
                    "id": "rev1",
                    "captured_unix": 1,
                    "reason": "test",
                    "source": "import",
                    "capture_provider": provider,
                    "roots": [],
                    "file_count": 0,
                    "total_bytes": 0
                }]
            })
            .to_string()
        };
        fs::write(set.join("index.json"), index("emulator")).fixture("index");
        let mut findings = Vec::new();
        collect_bound_save_set_findings(&root, "p", &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "saves.bound-machine-state");
        assert!(findings[0].evidence.iter().any(|line| line == "main"));

        fs::write(set.join("index.json"), index("save-file")).fixture("index");
        let mut findings = Vec::new();
        collect_bound_save_set_findings(&root, "p", &mut findings);
        assert!(findings.is_empty(), "a file-state set is playable");
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_save_files_missing_from_storage()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-save-objects-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let sets = super::super::save_sets::save_sets_root(&root);
        let set = sets.join("main");
        fs::create_dir_all(set.join("revisions").join("rev1").join("roots").join("0"))
            .fixture("revision dir");
        fs::write(
            set.join("revisions")
                .join("rev1")
                .join("roots")
                .join("0")
                .join("GTASAsf2.b"),
            b"legacy",
        )
        .fixture("legacy copy");
        fs::write(
            set.join("index.json"),
            serde_json::json!({
                "version": 1,
                "name": "main",
                "active": "rev1",
                "revisions": [{
                    "id": "rev1",
                    "captured_unix": 1,
                    "reason": "test",
                    "source": "live",
                    "roots": [{
                        "label": "saves",
                        "total_bytes": SAMPLE_BYTES,
                        "files": [
                            {"path": "GTASAsf1.b", "sha256": "sha256:missing", "bytes": 1},
                            {"path": "GTASAsf2.b", "sha256": "sha256:legacy", "bytes": 1}
                        ]
                    }],
                    "file_count": SAMPLE_FILE_COUNT,
                    "total_bytes": SAMPLE_BYTES
                }]
            })
            .to_string(),
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_save_set_findings(&root, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "saves.objects-missing");
        assert_eq!(findings[0].evidence.len(), 1, "legacy copies are not damage");
        assert!(findings[0].evidence[0].contains("GTASAsf1.b"));
        remove_fixture(&root);
    }

    #[test]
    fn doctor_names_stale_and_hardlinked_environments()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-environment-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "deployment".to_string(),
            serde_json::json!("environment"),
        );
        write_profile_json(&root, &profile).fixture("write profile");
        let deployments = state.join("deployments").join("p");
        // A built environment has its root; a manifest alone is a build that
        // never finished.
        fs::create_dir_all(deployments.join("root")).fixture("deployments");
        fs::write(
            deployments.join("environment.json"),
            serde_json::json!({
                "version": 1,
                "profile": "p",
                "install_root": root.display().to_string(),
                "environment_root": root.join("env").display().to_string(),
                "created_unix": 0,
                "write_isolated": false,
                "recipe_sha256": "sha256:test",
                "base": [],
                "overlay": [],
                "stats": {"linked_base_files": 1},
            })
            .to_string(),
        )
        .fixture("manifest");
        let mut findings = Vec::new();
        collect_environment_deployment_findings(&root, "p", &mut findings);
        let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
        assert!(ids.contains(&"environment.stale"), "{ids:?}");
        assert!(ids.contains(&"environment.hardlinked"), "{ids:?}");

        fs::remove_file(deployments.join("environment.json")).fixture("remove manifest");
        let mut findings = Vec::new();
        collect_environment_deployment_findings(&root, "p", &mut findings);
        assert_eq!(findings[0].id, "environment.missing");
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_unresolvable_winner_overrides()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(source.join("files")).expect("create fixture");
        fs::write(source.join("files").join("x.cs"), b"x").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"modloader/A","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            format!(
                r#"{{"version":1,"name":"default","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/*/x.cs":"b"}}}}"#,
                state
                    .join("mods")
                    .join("a")
                    .join("mod.json")
                    .display()
                    .to_string()
                    .replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.category == "winners"));
        remove_fixture(&root);
    }

    #[test]
    fn doctor_names_a_library_folder_an_aborted_import_left_behind()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-library-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        // A kept, referenced library carries its import manifest.
        let kept = state.join("library").join("kept");
        fs::create_dir_all(kept.join("source")).expect("create fixture");
        fs::write(kept.join("source").join("x.cs"), b"x").expect("write fixture");
        fs::write(kept.join("import.json"), b"{}").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("kept")).expect("create fixture");
        fs::write(
            state.join("mods").join("kept").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"kept","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                kept.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        // The failed encrypted import left an empty folder and no manifest.
        fs::create_dir_all(state.join("library").join("aborted")).expect("create fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "library.unreferenced")
            .expect("aborted library is named");
        assert!(
            finding.evidence.iter().any(|line| line == "aborted"),
            "{:?}",
            finding.evidence
        );
        assert!(
            !finding.evidence.iter().any(|line| line == "kept"),
            "a referenced library with a manifest is not reported: {:?}",
            finding.evidence
        );
        remove_fixture(&root);
    }

    #[test]
    fn doctor_names_a_profile_or_mod_config_that_does_not_parse()
    {
        // A truncated profile or mod.json breaks every command that reads it,
        // and doctor's own passes skipped it: it was the one place to look,
        // and it said nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-unreadable-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(state.join("profiles").join("broken.json"), br#"{"version":1,"mods":["#).expect("write fixture");
        fs::create_dir_all(state.join("mods").join("cut")).expect("create fixture");
        fs::write(state.join("mods").join("cut").join("mod.json"), br#"{"id":"#).expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "state.unreadable")
            .expect("unreadable manager files are named");
        assert!(
            finding.evidence.iter().any(|line| line.contains("broken.json")),
            "{:?}",
            finding.evidence
        );
        assert!(
            finding.evidence.iter().any(|line| line.contains("cut")),
            "{:?}",
            finding.evidence
        );
        remove_fixture(&root);
    }

    #[test]
    fn a_runtime_loader_hint_names_bootstrap_install_not_prepare_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-hint-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            r#"{"version":1,"name":"default","mods":[{"id":"scripthookv","enabled":true,"load_order":100,"config":"x"}]}"#,
        )
        .expect("write fixture");

        let hint = provider_hint(
            &root,
            &[("scripthookv".to_string(), "dinput8.dll".to_string())],
        );
        assert!(hint.contains("bootstrap-install scripthookv"), "{hint}");
        assert!(!hint.contains("prepare-run"), "{hint}");

        let hint = provider_hint(
            &root,
            &[("scripthookv".to_string(), "ScriptHookV.dll".to_string())],
        );
        assert!(hint.contains("already enabled"), "{hint}");
        assert!(hint.contains("prepare-run"), "{hint}");
        assert!(!hint.contains("enable it in the profile"), "{hint}");
        assert!(!hint.contains("bootstrap-install"), "{hint}");

        let hint = provider_hint(
            &root,
            &[("other_mod".to_string(), "ScriptHookV.dll".to_string())],
        );
        assert!(hint.contains("enable it in the profile"), "{hint}");
        remove_fixture(&root);
    }

    #[test]
    fn gta_iv_doctor_uses_the_active_profile_and_reports_runs()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(
            root.join("ScriptHookDotNet.log"),
            "Loaded scripts\nException: NullReferenceException in MyScript\n",
        )
        .expect("write fixture");
        fs::create_dir_all(root.join("scripts")).expect("create fixture");
        fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll")
            .expect("write fixture");
        fs::write(root.join("dinput8.dll"), b"dll").expect("write fixture");
        fs::write(root.join("dsound.dll"), b"dll").expect("write fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","variant":"bogus","mods":[]}"#,
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert_eq!(report.profile, "default");
        assert!(!report.profile.contains("not managed"));
        // An unknown profile variant would block the launch; doctor names it.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "launch.target"));
        // Script-log errors are surfaced as a warning with the offending line.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.log.errors"));
        // .net.dll scripts without their loaders are called out.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.scripts.missing_dotnet_loader"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.scripts.missing_scripthook"));
        // Two proxy loaders can double-load plugins.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.asi_loader_duplicate"));
        remove_fixture(&root);
    }

    #[test]
    fn saints_row3_doctor_reports_changelist()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sr3-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
        fs::write(root.join("changelist.txt"), "985785\n").expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.changelist" && finding.title.contains("985785")
        }));
        remove_fixture(&root);
    }

    #[test]
    fn saints_row3_remastered_doctor_reports_cache_archives()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sr3r-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("cache")).expect("create fixture");
        fs::create_dir_all(root.join("dumps")).expect("create fixture");
        fs::write(root.join("SRTTR.exe"), b"exe").expect("write fixture");
        fs::write(root.join("cache").join("characters.vpp_pc"), b"vpp")
            .expect("write fixture");
        fs::create_dir_all(root.join("dumps").join("SRTTR_20260101-000000"))
            .expect("create fixture");
        let build_id: Vec<u8> = "build-42"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        fs::write(
            root.join("dumps")
                .join("SRTTR_20260101-000000")
                .join("build_id.txt"),
            build_id,
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.remastered_archives"
                && finding.detail.contains("1 .vpp_pc")
        }));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.crash_dumps" && finding.detail.contains("build-42")
        }));
        remove_fixture(&root);
    }

    #[test]
    fn saints_row2_doctor_notes_juiced_and_mods()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sr2-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("Mods").join("SomeMod")).expect("create fixture");
        fs::create_dir_all(root.join("Juiced")).expect("create fixture");
        fs::create_dir_all(root.join("Juiced").join("CrashDumps")).expect("create fixture");
        fs::write(
            root.join("Juiced")
                .join("CrashDumps")
                .join("sr2_pc.exe.20260101120000.dmp"),
            b"dump",
        )
        .expect("write fixture");
        fs::write(
            root.join("Juiced").join("CrashDumps").join("DMPSHERE"),
            b"placeholder",
        )
        .expect("write fixture");
        fs::write(root.join("SR2_pc.exe"), b"exe").expect("write fixture");
        fs::write(root.join("SR2_pc.exe.bak"), b"exe").expect("write fixture");
        fs::create_dir_all(root.join("patches")).expect("create fixture");
        fs::write(root.join("patches").join("xdelta3.exe"), b"exe")
            .expect("write fixture");
        fs::create_dir_all(root.join("Juiced").join("logs")).expect("create fixture");
        fs::write(root.join("Juiced").join("logs").join("LOGSHERE"), b"placeholder")
            .expect("write fixture");
        fs::write(
            root.join("Juiced").join("logs").join("game.log"),
            "loaded mods\nERROR: SomeMod failed to load\n",
        )
        .expect("write fixture");
        fs::write(root.join("Mods").join("SomeMod").join("a.xtbl"), b"x")
            .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "saints-row.juiced"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "saints-row.mods"
                && finding.detail.contains("1 folder(s)")
                && finding.detail.contains("0 Juiced core")));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "saints-row.patched_exe_backup"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "saints-row.patch_assets"));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.juiced_logs" && finding.detail.contains("game.log")
        }));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.juiced_log_errors"
                && finding
                    .evidence
                    .iter()
                    .any(|line| line.contains("SomeMod failed"))
        }));
        assert!(!report
            .findings
            .iter()
            .any(|finding| finding.id == "saints-row.mods_without_juiced"));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.juiced_crash_dumps"
                && finding.title.contains("1 Juiced")
                && finding.detail.contains("2026-01-01 12:00:00")
        }));
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_missing_profile_root_sources()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sources-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        ensure_state(&root).expect("create state");
        let state = state_directory(&root);
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let missing_source = state.join("library").join("gone").join("source");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"modloader/Gone","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                missing_source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            format!(
                r#"{{"version":1,"name":"default","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "profile.missing_source" && finding.title.contains("gone")
        }));
        remove_fixture(&root);
    }

    #[test]
    fn doctor_checks_the_source_of_an_optional_selected_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-optional-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        ensure_state(&root).expect("create state");
        let state = state_directory(&root);
        let config_dir = state.join("mods").join("optional-gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let missing_source = state.join("library").join("optional-gone").join("source");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"optional-gone","package":"x","source_root":"{}","enabled":true,"included_options":["1080p +"],"install_roots":[{{"source":"1080p +/fonts.dat","target":"modloader/OptionalGone","kind":"modloader","enabled":true,"optional":true}}],"available_options":["1080p +"]}}"#,
                missing_source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            format!(
                r#"{{"version":1,"name":"default","mods":[{{"id":"optional-gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "profile.missing_source" && finding.title.contains("optional-gone")
        }));
        remove_fixture(&root);
    }

    #[test]
    fn gta_v_doctor_reports_scripts_and_mods_folder()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-v-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        fs::write(root.join("dinput8.dll"), b"dll").expect("write fixture");
        fs::write(root.join("ScriptHookV.dll"), b"dll").expect("write fixture");
        fs::create_dir_all(root.join("scripts")).expect("create fixture");
        fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll")
            .expect("write fixture");
        fs::create_dir_all(root.join("BattlEye")).expect("create fixture");
        fs::create_dir_all(root.join("mods").join("update")).expect("create fixture");
        fs::write(root.join("mods").join("update").join("update.rpf"), b"rpf")
            .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert_eq!(report.profile, "default");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-v.scripts.missing_dotnet_loader"));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "gta-v.mods_folder" && finding.detail.contains("active")
        }));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-v.battleye"));
        remove_fixture(&root);
    }

    #[test]
    fn exit_code_is_healthy_warnings_or_errors()
    {
        let healthy = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings: Vec::new(),
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(healthy.exit_code(false), 0);
        assert_eq!(healthy.exit_code(true), 0);

        let mut findings = Vec::new();
        FindingDraft::new("test", "test.warning", Severity::Warning, "warn")
            .push(&mut findings);
        let warning = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(warning.exit_code(false), WARNING_EXIT_CODE);
        assert_eq!(warning.exit_code(true), 1);

        let mut findings = Vec::new();
        FindingDraft::new("test", "test.error", Severity::Error, "error")
            .push(&mut findings);
        let error = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(error.exit_code(false), 1);
    }

    #[test]
    fn suppressed_findings_do_not_count()
    {
        let mut findings = Vec::new();
        FindingDraft::new("test", "test.info", Severity::Error, "noise")
            .suppressed(true)
            .push(&mut findings);
        let report = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(report.summary.errors, 0);
        assert_eq!(report.exit_code(false), 0);
    }

    #[test]
    fn known_benign_log_lines_are_suppressed()
    {
        let dmaudio = classify_log_line(
            "Warning: Failed to startup plugin \"gta3.std.dmaudio\"",
            LogLineRole::Warning,
        );
        assert_eq!(dmaudio.severity, Severity::Info);
        assert!(dmaudio.suppressed);

        let rosa = classify_log_line(
            "[ASI] Failed to load module \"simplelimitadjuster_imgfiles.asi\"",
            LogLineRole::Error,
        );
        assert_eq!(rosa.severity, Severity::Warning);
        assert!(!rosa.suppressed);
    }

    #[test]
    fn matched_unmanaged_folders_are_not_advertised_as_adoptable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-unmanaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
            .expect("create fixture");
        fs::create_dir_all(root.join("modloader").join("Mystery Mod"))
            .expect("create fixture");
        let dir = state_directory(&root)
            .join("mods")
            .join("immersive_weapons_pack");
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                dir.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
        let matched = findings
            .iter()
            .find(|finding| finding.id == "modloader.unmanaged_matched_folder")
            .expect("the matched folder has its own finding");
        assert!(matched.title.contains("Immersive Weapons Pack"));
        assert!(matched.title.contains("immersive_weapons_pack"));
        assert!(
            matched
                .suggested_fix
                .as_deref()
                .unwrap_or("")
                .contains("identity root")
        );
        // The generic adopt suggestion covers only the folder nothing matches.
        let generic = findings
            .iter()
            .find(|finding| finding.id == "modloader.unmanaged_folders")
            .expect("the unmatched folder keeps the adopt finding");
        assert!(generic.evidence.iter().any(|item| item == "Mystery Mod"));
        assert!(!generic
            .evidence
            .iter()
            .any(|item| item == "Immersive Weapons Pack"));
        remove_fixture(&root);
    }

    #[test]
    fn identity_root_override_marks_the_live_folder_managed()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("modloader").join("Immersive Weapons Pack"))
            .expect("create fixture");
        let dir = state_directory(&root)
            .join("mods")
            .join("immersive_weapons_pack");
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"immersive_weapons_pack","name":"Immersive Weapons Pack","package":"{}","enabled":true,"install_roots":[{{"source":"Files","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                dir.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("stress.json"),
            format!(
                r#"{{"version":1,"name":"stress","mods":[{{"id":"immersive_weapons_pack","enabled":true,"load_order":100,"config":"{}","root_overrides":{{"Files":{{"target":"modloader/Immersive Weapons Pack"}}}}}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        set_active_profile(&root, "stress").expect("set active profile");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&root, &root, &mut findings);
        assert!(
            !findings
                .iter()
                .any(|finding| finding.id == "modloader.unmanaged_matched_folder"),
            "the profile's identity root owns the live folder: {findings:?}"
        );
        assert!(!findings.iter().any(|finding| finding.id == "modloader.unmanaged_folders"));
        remove_fixture(&root);
    }

    #[test]
    fn library_bootstrap_providers_name_the_imported_mod()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-providers-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("library").join("shv").join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("ScriptHookV.dll"), b"dll").expect("write fixture");
        let dir = state_directory(&root).join("mods").join("shv");
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"shv","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let providers = super::library_bootstrap_providers(&root, &["ScriptHookV.dll"]);
        assert_eq!(providers, vec![("shv".to_string(), "scripthookv.dll".to_string())]);
        assert!(super::library_bootstrap_providers(&root, &["version.dll"]).is_empty());
        remove_fixture(&root);
    }

    #[test]
    fn missing_sa_bootstrap_names_an_imported_provider()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sa-provider-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = root.join("library").join("loader").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("vorbisFile.dll"), b"dll").fixture("write fixture");
        let dir = state_directory(&root).join("mods").join("loader");
        fs::create_dir_all(&dir).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1,
            "id": "loader",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": []
        });
        fs::write(dir.join("mod.json"), serde_json::to_string(&document).fixture("json"))
            .fixture("write fixture");

        let report = collect_doctor_report(&root).fixture("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "bootstrap.vorbisFile.dll.missing")
            .fixture("missing loader finding");
        assert!(
            finding.detail.contains("imported mod `loader`"),
            "detail: {}",
            finding.detail
        );
        remove_fixture(&root);
    }

    #[test]
    fn doctor_warns_about_a_missing_in_place_package_source()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-local-package-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .expect("write fixture");
        let manifest_dir = state.join("local-packages").join("devmod");
        fs::create_dir_all(&manifest_dir).expect("create fixture");
        fs::write(
            manifest_dir.join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "devmod",
                "name": "devmod",
                "source": root.join("gone").display().to_string(),
                "target": "modloader/DevMod",
                "kind": "dev",
                "files": 1,
                "bytes": 1,
            })
            .to_string(),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "local-packages.devmod.source-missing")
            .expect("a missing in-place source is reported");
        assert_eq!(finding.severity, Severity::Warning);
        assert!(finding.evidence.iter().any(|evidence| evidence.contains("gone")));
        assert!(report.summary.warnings >= 1);
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_steam_install_state_and_special_k_blacklists()
    {
        let library = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-tools-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = library
            .join("steamapps")
            .join("common")
            .join("Probe Game");
        fs::create_dir_all(&game_root).expect("create fixture");
        let steamapps = library.join("steamapps");
        fs::write(
            steamapps.join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"2\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .expect("write manifest");
        let special_k = library.join("SpecialK");
        fs::create_dir_all(special_k.join("Global")).expect("create fixture");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Probe Game\n",
        )
        .expect("write blacklist");

        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, Some(&special_k), &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "steam-app-not-installed"
                    && finding.severity == Severity::Warning),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "special-k-blacklisted"),
            "{findings:?}"
        );

        // The case the old check missed: a game SK does not blacklist is
        // injected, and a crash log is the evidence it hurt.
        fs::write(special_k.join("Global").join("blacklist.ini"), "")
            .expect("clear blacklist");
        let logs = special_k
            .join("Profiles")
            .join("Probe Game")
            .join("logs");
        fs::create_dir_all(&logs).expect("create profile logs");
        fs::write(logs.join("crash.log"), "Exception caught\nGame crashed\n")
            .expect("write crash log");
        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, Some(&special_k), &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "special-k-injection-crash"),
            "{findings:?}"
        );

        fs::write(
            steamapps.join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .expect("write installed manifest");
        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, None, &mut findings);
        assert!(
            !findings
                .iter()
                .any(|finding| finding.id.starts_with("steam-")),
            "{findings:?}"
        );
        fs::remove_dir_all(&library).expect("remove fixture");
    }

    #[test]
    fn doctor_reports_missing_runtime_layer_files_for_the_active_profile()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-runtime-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                root.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = crate::prelude::ProfileJson {
            name: "default".to_string(),
            ..Default::default()
        };
        profile.mods.push(crate::prelude::ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_doctor_report(&root).fixture("doctor");
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "a missing runtime file is reported"
        );
        assert!(
            report.summary.warnings >= 1,
            "the summary counts findings appended after the adapter report: {:?}",
            report.summary
        );

        let mut seeded = vec![Finding {
            id: "adapter-runtime".to_string(),
            severity: Severity::Warning,
            category: "runtime".to_string(),
            title: "d3d9.dll is missing".to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suppressed: false,
            suggested_fix: None,
        }];
        collect_runtime_layer_findings(&root, &root, &mut seeded);
        assert!(
            !seeded
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "a file another finding already names is not repeated"
        );

        fs::write(root.join("d3d9.dll"), b"proxy").fixture("install fixture");
        let report = collect_doctor_report(&root).fixture("doctor again");
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "an installed identical file clears the finding"
        );
        // Windows can report DirectoryNotEmpty while a just-read fixture or its
        // hash-cache entry is still being finalized. A failing cleanup here
        // fails the test, so retry it instead of asserting once.
        let mut removed = false;
        for _ in 0..WAIT_ATTEMPTS
        {
            if fs::remove_dir_all(&root).is_ok()
            {
                removed = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(removed, "test fixture directory could not be removed");
    }

    #[test]
    fn doctor_reports_bootstrap_install_drift()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("loader.asi"), b"loader")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": root.join("source").display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "bootstrap",
                "enabled": true,
                "optional": false
            }]
        });
        fs::write(state.join("mods").join("m").join("mod.json"), config.to_string())
            .fixture("write fixture");
        crate::workspace::install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(findings.is_empty(), "a fresh install is healthy");

        fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "bootstrap-install-drift"),
            "{findings:?}"
        );

        // A manifest left by a crash in progress is reported as recoverable,
        // not as drift the user must reconcile by hand.
        let manifest_path = state.join("bootstrap-installs").join("m.json");
        let mut manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).fixture("read manifest"),
        )
        .fixture("parse manifest");
        manifest["in_progress"] = serde_json::json!(true);
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
        )
        .fixture("write manifest");
        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "bootstrap-install-incomplete"),
            "{findings:?}"
        );
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_an_interrupted_trash_batch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-trash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let batch = crate::workspace::trash::trash_root(&root).join("interrupted");
        fs::create_dir_all(&batch).fixture("create fixture");
        let manifest = serde_json::json!({
            "version": 1,
            "created_unix": unix_now(),
            "in_progress": true,
            "entries": [{
                "original": root.join("victim.txt").display().to_string(),
                "trashed": "file/0-victim.txt",
                "kind": "file"
            }]
        });
        fs::write(
            batch.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).fixture("serialize"),
        )
        .fixture("write manifest");
        let mut findings = Vec::new();
        collect_trash_findings(&root, &mut findings);
        let finding = findings
            .iter()
            .find(|finding| finding.id == "trash-batch-incomplete")
            .fixture("interrupted trash batch is reported");
        assert!(
            finding
                .suggested_fix
                .as_deref()
                .is_some_and(|fix| fix.contains("trash restore interrupted")),
            "{finding:?}"
        );
        remove_fixture(&root);
    }

    #[test]
    fn doctor_reports_another_managed_modloader_profile_left_active()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-managed-profile-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(&state).expect("create fixture");
        fs::create_dir_all(root.join("modloader")).expect("create fixture");
        fs::write(state.join("active-profile"), b"stress-test").expect("write fixture");
        fs::write(
            root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = SAMM_save-july-2026\n",
        )
        .expect("write fixture");

        let mut findings = Vec::new();
        super::collect_modloader_ini_findings(&root, &root, &mut findings);
        let finding = findings
            .iter()
            .find(|finding| finding.id == "activation.managed_profile_inactive")
            .expect("another managed profile left active is reported");
        assert!(
            finding.detail.contains("SAMM_save-july-2026")
                && finding.detail.contains("SAMM_stress-test")
                && finding.detail.contains("not been materialized"),
            "{finding:?}"
        );
        remove_fixture(&root);
    }

    const FINISHED_UNIX: u64 = 2;
    const MANUAL_JOURNAL_AGE_SECS: u64 = 60;
    #[test]
    fn a_manual_edit_journal_is_not_reported_as_a_run_pending_cleanup()
    {
        // Doctor's own fixes (a ModLoader prune, a priority apply) are
        // journaled edits. The newest journal of any kind was taken as the
        // last run: having no launch outcome, it was reported as a run to
        // clean up (cleaning it up undoes the fix), and it hid the real
        // failed run before it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-manual-journal-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        fs::create_dir_all(&journals).expect("create fixture");
        let run = journals.join("run-1.journal");
        fs::write(&run, "version=1\ntxid=run-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n")
            .expect("write run journal");
        crate::planning::write_run_outcome(
            &state,
            &crate::planning::RunOutcome {
                version: 1,
                txid: crate::planning::txid_from_journal(&run),
                profile: "p".to_string(),
                result: crate::planning::RUN_RESULT_GAME_ERROR.to_string(),
                exit_code: Some(1),
                duration_ms: None,
                launch_args: Vec::new(),
                started_unix: 1,
                finished_unix: FINISHED_UNIX,
            },
        )
        .expect("record the failed run");
        let manual = journals.join("manual-modloader-prune-2.journal");
        fs::write(&manual, "version=1\ntxid=manual-modloader-prune-2\nmode=manual-edit\ncreated_unix=2\n")
            .expect("write manual journal");
        fs::OpenOptions::new()
            .write(true)
            .open(&manual)
            .and_then(|file| file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(MANUAL_JOURNAL_AGE_SECS)))
            .expect("the manual edit is the newest journal");

        let mut findings = Vec::new();
        super::collect_run_findings(&root, &mut findings);

        let ids: Vec<&str> = findings.iter().map(|finding| finding.id.as_str()).collect();
        assert!(ids.contains(&"run.last_failed"), "the failed run is still reported: {ids:?}");
        assert!(!ids.contains(&"run.pending_cleanup"), "a manual edit is no run: {ids:?}");
        remove_fixture(&root);
    }
    #[test]
    fn a_folder_a_permanent_install_wrote_is_not_reported_unmanaged()
    {
        // A permanent install writes its ModLoader folder and records it in
        // a journal, which uninstalls it; it keeps no mod config. Doctor knew
        // folders only from mod configs, so it reported the install's folder
        // as one the manager cannot disable or remove, and suggested adopting
        // it as if it had been put there by hand.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-installed-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(game.join("modloader").join("Mystery Mod")).fixture("create fixture");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        let package = root.join("CarPack");
        fs::create_dir_all(package.join("CarPack")).fixture("create package");
        fs::write(package.join("CarPack").join("infernus.dff"), b"model").fixture("write model");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install");
        let installed: Vec<String> = fs::read_dir(game.join("modloader"))
            .fixture("list modloader")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name != "Mystery Mod")
            .collect();
        assert_eq!(installed.len(), 1, "the install wrote one ModLoader folder: {installed:?}");

        let mut findings = Vec::new();
        super::collect_unmanaged_modloader_findings(&game, &game, &mut findings);

        let reported: Vec<&String> = findings.iter().flat_map(|finding| finding.evidence.iter()).collect();
        assert!(!reported.contains(&&installed[0]), "the installed folder is managed: {reported:?}");
        assert!(reported.iter().any(|item| *item == "Mystery Mod"), "a hand-made folder still is: {reported:?}");
        remove_fixture(&root);
    }
    #[test]
    fn a_run_already_cleaned_up_is_not_reported_pending()
    {
        // A run prepared without a launch records no launch outcome. Doctor
        // took that alone to mean the run was still in the game folder, and
        // asked for a cleanup the run had already had.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-cleaned-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let header = "version=1\ndirs=journaled\ntxid=run-p-1\nprofile=p\nmode=ephemeral-run\ncreated_unix=1\n";
        fs::write(journals.join("run-p-1.journal"), format!("{header}rolled_back=2\n")).fixture("write a cleaned journal");

        let mut findings = Vec::new();
        collect_run_findings(&root, &mut findings);

        assert!(
            !findings.iter().any(|finding| finding.id == "run.pending_cleanup"),
            "{:?}",
            findings.iter().map(|finding| &finding.id).collect::<Vec<_>>()
        );

        fs::write(journals.join("run-p-1.journal"), header).fixture("write an applied journal");
        let mut findings = Vec::new();
        collect_run_findings(&root, &mut findings);
        assert!(findings.iter().any(|finding| finding.id == "run.pending_cleanup"), "a run still applied is reported");
        remove_fixture(&root);
    }
    #[test]
    fn doctor_names_an_environment_whose_profile_is_gone()
    {
        // A backup restore drops a profile created after the backup and
        // leaves its built environment, a full copy of the game, in
        // deployments/. Nothing launches, rebuilds or cleans it up, and no
        // view listed it, so it stayed on disk unseen.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-orphan-environment-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(state.join("profiles").join("kept.json"), b"{\"name\":\"kept\",\"mods\":[]}")
            .fixture("write fixture");
        for profile in ["kept", "gone"]
        {
            let environment = state.join("deployments").join(profile).join("root");
            fs::create_dir_all(&environment).fixture("create fixture");
            fs::write(environment.join("gta_sa.exe"), b"exe").fixture("write fixture");
        }

        let report = collect_doctor_report(&root).fixture("doctor report");

        let named: Vec<&Finding> = report
            .findings
            .iter()
            .filter(|finding| finding.id.starts_with("environment.") && finding.id.ends_with(".orphaned"))
            .collect();
        assert_eq!(named.len(), 1, "only the environment without a profile: {named:?}");
        let fix = named.first().and_then(|finding| finding.suggested_fix.as_deref());
        assert!(fix.is_some_and(|fix| fix.contains("environment delete gone --yes")), "{named:?}");
        remove_fixture(&root);
    }
}

/// A built environment whose profile no longer exists is a full copy of the
/// game that nothing reaches again: no launch, rebuild or gc names it, and
/// the environment views list only profiles that exist. A backup restore
/// drops profiles created after the backup and leaves their environments; so
/// did deleting or renaming a profile before its environment was retired with
/// it, and so does removing a profile file by hand. Each is named with its
/// size and the command that moves it to the trash.
fn collect_orphaned_environment_findings(game_root: &Path, findings: &mut Vec<Finding>)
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
        let bytes = super::snapshot_age::tree_bytes(&path);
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
