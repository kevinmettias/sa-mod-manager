//! The doctor report: severities, findings, the summary and exit code, and the text printout.

use super::{Serialize, RunOutcome, SaveSession, Path, unix_now, human_datetime};

/// Exit code used when findings exist but none is an error.
pub(super) const WARNING_EXIT_CODE: i32 = 2;

/// How serious a doctor finding is. Suppressed findings are still present in the
/// JSON report but do not affect the summary or exit code.
pub use crate::model::Severity;

/// A label with its value, as "Program" with "Game.exe".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fact
{
    pub label: String,
    pub value: String,
}

impl Fact
{
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self
    {
        return Self { label: label.into(), value: value.into() };
    }
}

/// One evidence-backed health finding. `id` is stable so the UI can group or
/// link findings; `evidence` holds paths/log excerpts rather than prose only.
#[derive(Clone, Debug, Serialize)]
pub struct Finding
{
    pub id: String,
    pub severity: Severity,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub evidence: Vec<String>,
    /// It does not count: its doctor knows it as harmless, or the user put it aside.
    pub suppressed: bool,
    /// The user put it aside, and can bring it back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub put_aside: bool,
    /// What this only states about the game as it is, where nothing is to be done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fact: Option<Fact>,
    pub suggested_fix: Option<String>,
    /// The mod whose loader files mend this when `bootstrap-install` puts them
    /// into the game folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_from: Option<String>,
}

impl Finding
{
    /// Whether this is about what mods need of the game's folder: their loaders, and
    /// a program that these work with. The game by itself starts without it.
    pub fn is_need_of_mods(&self) -> bool
    {
        return self.category == "bootstrap" || self.id.ends_with(".runtime_missing");
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DoctorSummary
{
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
}

/// A complete, serializable health report for one game folder.
#[derive(Clone, Debug, Serialize)]
pub struct DoctorReport
{
    pub version: u32,
    pub game_root: String,
    pub generated_unix: u64,
    pub profile: String,
    pub activated_profile: Option<String>,
    pub summary: DoctorSummary,
    pub findings: Vec<Finding>,
    /// What the safe fixes would change now, one line for each.
    pub safe_fixes: Vec<String>,
    pub latest_journal: Option<String>,
    pub last_run: Option<RunOutcome>,
    /// The newest managed save session for the active profile. Environment
    /// launches have no journal, so this is the only record of their exit.
    pub latest_session: Option<SaveSession>,
    /// The tree an environment profile actually launched, when it has one.
    pub environment_root: Option<String>,
}

/// The inputs a doctor report is built from.
pub(super) struct DoctorReportSeed<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) profile: String,
    pub(super) activated_profile: Option<String>,
    pub(super) findings: Vec<Finding>,
    pub(super) latest_journal: Option<String>,
    pub(super) last_run: Option<RunOutcome>,
}

impl DoctorReport
{
    pub(super) fn new(seed: DoctorReportSeed<'_>) -> Self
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
            safe_fixes: Vec::new(),
            latest_journal,
            last_run,
            latest_session: None,
            environment_root: None,
        };
    }

    /// Add findings computed after the adapter report (shared checks) and keep
    /// the summary truthful.
    pub(super) fn append_findings(&mut self, findings: Vec<Finding>)
    {
        self.findings.extend(findings);
        self.summary = summarize_findings(&self.findings);
    }

    /// 0 healthy, 1 errors, 2 warnings-only. `strict` promotes warnings to 1.
    pub fn exit_code(&self, strict: bool) -> i32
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

    pub fn print_text(&self, show_suppressed: bool)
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
            let loader_label = crate::workspace::loader_label(Path::new(&self.game_root));
            println!("activated {loader_label} profile: {activated}");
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
        for fix in &self.safe_fixes
        {
            println!("safe fix waiting (`doctor --fix`): {fix}");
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

pub(super) fn summarize_findings(findings: &[Finding]) -> DoctorSummary
{
    let mut summary = DoctorSummary::default();
    for finding in findings.iter().filter(|finding| !finding.suppressed)
    {
        match finding.severity
        {
            Severity::Info => summary.infos = summary.infos.saturating_add(1),
            Severity::Warning => summary.warnings = summary.warnings.saturating_add(1),
            Severity::Error => summary.errors = summary.errors.saturating_add(1),
        }
    }
    return summary;
}
