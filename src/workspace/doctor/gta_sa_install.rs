//! GTA San Andreas install checks: loader infrastructure, game version, CLEO, the vanilla baseline and catalog dependencies.

use super::{Path, Finding, FindingDraft, Severity, inspect_infrastructure, infrastructure_provider_files, library_bootstrap_providers, infrastructure_requirement, provider_hint, detect_game_version, detect_cleo_runtime, CleoRuntime, collect_cleo_diagnostics};

pub(super) const CHANGED_SAMPLE_LIMIT: usize = 8;

/// Report vanilla game files that no longer match the user's baseline.
pub(super) fn collect_baseline_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(Some(diff)) = super::super::baseline::diff_baseline(game_root) else {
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

/// Report catalog dependencies that are expected but absent. Optional entries
/// stay silent so a disabled optional mod does not turn into a warning.
pub(super) fn collect_dependency_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    for status in super::super::dependencies::collect_dependency_status(game_root)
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

pub(super) fn collect_infrastructure_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let items = inspect_infrastructure(runtime_root);
    let context = crate::game::GameContext::resolve(runtime_root);
    let executable_names = context.bootstrap_executable_names();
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
    let mut push_missing = |item: &super::super::infrastructure::InfrastructureItem,
                            severity: Severity,
                            title: &str,
                            findings: &mut Vec<Finding>| {
        if item.present
        {
            return;
        }
        let relative = item.relative.as_str();
        let wanted = infrastructure_provider_files(item);
        let wanted_refs: Vec<&str> = wanted.iter().map(String::as_str).collect();
        let providers = library_bootstrap_providers(game_root, &wanted_refs);
        let mut detail = infrastructure_requirement(item);
        if !providers.is_empty()
        {
            detail = format!("{detail} {}", provider_hint(game_root, &providers));
        }
        FindingDraft::new("bootstrap", &format!("bootstrap.{relative}.missing"), severity, title)
            .detail(detail)
            .evidence(vec![runtime_root.join(relative).display().to_string()])
            .push(findings);
    };
    for (key, severity, title) in [
        ("modloader.asi", Severity::Error, "ModLoader ASI is missing"),
        ("modloader", Severity::Error, "ModLoader folder is missing"),
        ("CLEO.asi", Severity::Warning, "CLEO ASI is missing"),
        ("CLEO", Severity::Warning, "CLEO folder is missing"),
    ]
    {
        let Some(item) = items.iter().find(|item| item.relative == key) else {
            continue;
        };
        push_missing(item, severity, title, findings);
    }
    if let Some(item) = items.iter().find(|item| item.is_loader)
    {
        push_missing(item, Severity::Warning, "No ASI loader is installed", findings);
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

pub(super) fn collect_version_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(exe) = crate::game::GameContext::resolve(game_root)
        .bootstrap_executable_names()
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

pub(super) fn collect_cleo_findings(game_root: &Path, findings: &mut Vec<Finding>)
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
