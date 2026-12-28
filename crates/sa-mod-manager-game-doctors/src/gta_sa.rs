//! GTA San Andreas install checks: loader infrastructure, game version, CLEO,
//! the vanilla baseline and catalog dependencies.

use sa_mod_manager_file_system::sandbox_fs as fs;
use crate::files::file_name;
use crate::finding::{Finding, FindingDraft, Severity};
use sa_mod_manager_cleo_runtime::{CleoDiagnostics, CleoRuntime};
use sa_mod_manager_gta_sa_version::{GameVersion, detect_game_version_bytes};
use std::path::Path;

/// How many changed and missing baseline paths one finding samples.
const CHANGED_SAMPLE_LIMIT: usize = 8;

/// Non-clean baseline drift reported by the host.
pub struct BaselineDrift
{
    pub changed: Vec<String>,
    pub missing: Vec<String>,
}

/// One catalog dependency status the host resolved.
pub struct DependencyInput
{
    pub id: String,
    pub name: String,
    pub found: bool,
    pub optional: bool,
    pub required_by: Vec<String>,
    pub has_source: bool,
}

/// One package-declared infrastructure presence check the host resolved.
pub struct InfrastructureCheck
{
    pub label: String,
    pub relative: String,
    pub present: bool,
    pub provider_files: Vec<String>,
    pub requirement: Option<String>,
    pub from_settings: bool,
    pub missing_severity: Option<String>,
    pub missing_title: Option<String>,
}

/// Package- and manager-resolved inputs for a GTA SA doctor report.
pub struct GtaSaContext<'a>
{
    /// The tree the profile launches (the environment when one is active).
    pub runtime_root: &'a Path,
    pub baseline: Option<BaselineDrift>,
    pub dependencies: &'a [DependencyInput],
    pub infrastructure: &'a [InfrastructureCheck],
    pub bootstrap_executable_names: &'a [String],
    pub cleo_runtime: CleoRuntime,
    pub cleo_diagnostics: Option<&'a CleoDiagnostics>,
    pub provider_hint: &'a dyn Fn(&[&str]) -> Option<String>,
}

impl GtaSaContext<'_>
{
    fn detail_with_provider_hint(&self, base: &str, names: &[&str]) -> String
    {
        return match (self.provider_hint)(names)
        {
            Some(hint) => format!("{base} {hint}"),
            None => base.to_string(),
        };
    }
}

pub fn collect_gta_sa_findings(context: &GtaSaContext<'_>) -> Vec<Finding>
{
    let mut findings = Vec::new();
    collect_infrastructure_findings(context, &mut findings);
    collect_version_findings(context, &mut findings);
    collect_cleo_findings(context, &mut findings);
    collect_dependency_findings(context, &mut findings);
    collect_baseline_findings(context, &mut findings);
    return findings;
}

/// Report vanilla game files that no longer match the user's baseline.
fn collect_baseline_findings(context: &GtaSaContext<'_>, findings: &mut Vec<Finding>)
{
    let Some(diff) = &context.baseline else
    {
        return;
    };
    if diff.changed.is_empty() && diff.missing.is_empty()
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

/// Report catalog dependencies that are expected but absent. Optional entries
/// stay silent so a disabled optional mod does not turn into a warning.
fn collect_dependency_findings(context: &GtaSaContext<'_>, findings: &mut Vec<Finding>)
{
    for status in context.dependencies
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

fn collect_infrastructure_findings(context: &GtaSaContext<'_>, findings: &mut Vec<Finding>)
{
    let items = context.infrastructure;
    let executable_names = context.bootstrap_executable_names;
    let has_exe = items.iter().any(|item| {
        item.present
            && (executable_names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&item.relative))
                || item.relative.to_ascii_lowercase().ends_with(".exe"))
    });
    if !has_exe
    {
        let expected = if executable_names.is_empty()
        {
            "a game executable".to_string()
        }
        else
        {
            executable_names.join(" or ")
        };
        FindingDraft::new(
            "bootstrap",
            "bootstrap.exe_missing",
            Severity::Error,
            "No GTA SA executable found",
        )
        .detail(format!("Expected {expected} in the tree the profile launches."))
        .fix("Restore the clean 1.0 US executable (or Steam-verify/re-downgrade).")
        .push(findings);
    }
    let push_missing = |item: &InfrastructureCheck,
                        severity: Severity,
                        title: &str,
                        findings: &mut Vec<Finding>| {
        if item.present
        {
            return;
        }
        let relative = item.relative.as_str();
        let mut wanted = vec![relative.to_string()];
        wanted.extend(item.provider_files.iter().cloned());
        let wanted_refs: Vec<&str> = wanted.iter().map(String::as_str).collect();
        let base = item.requirement.clone().unwrap_or_else(|| {
            format!("{} is required by the runtime layer.", item.relative)
        });
        let detail = context.detail_with_provider_hint(&base, &wanted_refs);
        FindingDraft::new("bootstrap", &format!("bootstrap.{relative}.missing"), severity, title)
            .detail(detail)
            .evidence(vec![context.runtime_root.join(relative).display().to_string()])
            .push(findings);
    };
    for item in items.iter().filter(|item| item.missing_severity.is_some())
    {
        let severity = match item.missing_severity.as_deref()
        {
            Some("error") => Severity::Error,
            Some("warning") => Severity::Warning,
            Some("info") => Severity::Info,
            _ => continue,
        };
        let title = item
            .missing_title
            .clone()
            .unwrap_or_else(|| format!("{} is missing", item.label));
        push_missing(item, severity, &title, findings);
    }
    for item in items.iter().filter(|item| item.from_settings && !item.present)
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

fn collect_version_findings(context: &GtaSaContext<'_>, findings: &mut Vec<Finding>)
{
    let Some(exe) = context
        .bootstrap_executable_names
        .iter()
        .map(|name| context.runtime_root.join(name))
        .find(|path| fs::exists(&path))
    else
    {
        return;
    };
    let version = match fs::read(&exe)
    {
        Ok(bytes) => detect_game_version_bytes(&bytes),
        Err(_) => GameVersion::Unreadable,
    };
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
    .fact("Program", format!("{}, {version}", file_name(&exe)))
    .detail(format!("{}", exe.display()))
    .push(findings);
}

fn collect_cleo_findings(context: &GtaSaContext<'_>, findings: &mut Vec<Finding>)
{
    let runtime = context.cleo_runtime;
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
    let Some(diagnostics) = context.cleo_diagnostics else
    {
        return;
    };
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
