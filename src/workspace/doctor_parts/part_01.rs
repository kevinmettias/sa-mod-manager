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
        if let Some(journal) = &self.latest_journal
        {
            println!("latest journal: {journal}");
        }
        if let Some(last_run) = &self.last_run
        {
            println!(
                "last run: {} ({}, exit {:?}, {} ms)",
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
    let mut report = collect_adapter_doctor_report(game_root)?;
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
    collect_runtime_layer_findings(game_root, &mut report.findings);
    collect_bootstrap_install_findings(game_root, &mut report.findings);
    collect_game_compat_findings(game_root, &mut report.findings);
    collect_trash_findings(game_root, &mut report.findings);
    collect_state_backup_findings(game_root, &mut report.findings);
    collect_save_session_findings(game_root, &mut report.findings);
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
