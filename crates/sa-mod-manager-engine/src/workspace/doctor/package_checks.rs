//! What a package declares as data: the checks and log phrases of its
//! `diagnostics.toml`, and the runtimes of its `infrastructure.toml`. Before
//! that, the packages that did not load and a folder none of them recognizes.

use super::{Finding, FindingDraft, Path, RunContent, Severity, fs, imported_provider_hint};
use crate::capabilities::package_store::DiagnosticsSpec;
use crate::workspace::infrastructure::InfrastructureItem;
use crate::workspace::package_problems::collect_package_problems;
use crate::workspace::{infrastructure_provider_files, inspect_infrastructure};

/// Report every package that did not load, and the game folder when no loaded
/// package recognizes it. A package that did not load is a problem of this game
/// only when the game has no other: one it depends on would have taken it along.
pub(super) fn collect_package_problem_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let severity = if crate::game::game_root_is_recognized(game_root)
    {
        Severity::Info
    }
    else
    {
        Severity::Warning
    };
    for problem in collect_package_problems(&[game_root.to_path_buf()])
    {
        let kind = problem.kind.as_str();
        let id = match &problem.package
        {
            Some(package) => format!("packages.{kind}.{package}"),
            None => format!("packages.{kind}"),
        };
        FindingDraft::new("package", &id, severity, &problem.title)
            .detail(problem.detail)
            .evidence(problem.folder.iter().map(|folder| return format!("path: {}", folder.display())).collect())
            .fix(problem.remedy)
            .push(findings);
    }
}

/// Report every declared check and every declared log phrase that matches.
pub(super) fn collect_declared_findings(
    game_root: &Path,
    spec: &DiagnosticsSpec,
    run: &RunContent,
    findings: &mut Vec<Finding>,
)
{
    for check in &spec.checks
    {
        let path = game_root.join(&check.path);
        let present = run.brings(&check.path) || if check.directory { path.is_dir() } else { path.is_file() };
        let severity = match (present, check.required)
        {
            (true, _) => Severity::Info,
            (false, true) => Severity::Error,
            (false, false) => Severity::Warning,
        };
        let state = if present { "present" } else { "missing" };
        let draft = FindingDraft::new(
            "package",
            &format!("package.{}", check.id),
            severity,
            &format!("{} is {state}", check.label),
        );
        (if present { draft.fact(&check.label, "present") } else { draft })
        .detail(format!("{} ({state})", check.path))
        .evidence(vec![format!("path: {}", path.display())])
        .push(findings);
    }
    for log in &spec.logs
    {
        let path = game_root.join(&log.path);
        let Ok(text) = fs::read_to_string(&path) else
        {
            continue;
        };
        if !text.to_ascii_lowercase().contains(&log.contains.to_ascii_lowercase())
        {
            continue;
        }
        FindingDraft::new("package", &format!("package.log.{}", log.id), log.severity, &log.label)
            .detail(format!("{} matched `{}`", log.path, log.contains))
            .evidence(vec![format!("path: {}", path.display())])
            .push(findings);
    }
}

/// Report each declared runtime whose library file is not installed and not
/// brought by a run, unless the package's own doctor already named the file.
pub(super) fn collect_missing_runtime_findings(
    game_root: &Path,
    inspected_root: &Path,
    run: &RunContent,
    findings: &mut Vec<Finding>,
)
{
    for item in inspect_infrastructure(inspected_root)
    {
        let Some(kind) = item.runtime_kind.as_deref().filter(|_| return !item.present && !run.brings(&item.relative)) else
        {
            continue;
        };
        if findings.iter().any(|finding| return names_file(finding, &item.relative))
        {
            continue;
        }
        let severity = item
            .missing_severity
            .as_deref()
            .and_then(Severity::from_id)
            .unwrap_or(Severity::Info);
        FindingDraft::new(
            "runtime",
            &format!("runtime.{kind}.missing"),
            severity,
            &format!("{} is not installed", item.label),
        )
        .detail(missing_runtime_detail(game_root, &item))
        .evidence(vec![item.relative.clone()])
        .push(findings);
    }
}

fn missing_runtime_detail(game_root: &Path, item: &InfrastructureItem) -> String
{
    let files = infrastructure_provider_files(item);
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut detail = crate::workspace::infrastructure_requirement(item);
    if let Some(hint) = imported_provider_hint(game_root, &names)
    {
        detail.push(' ');
        detail.push_str(&hint);
    }
    return detail;
}

fn names_file(finding: &Finding, relative: &str) -> bool
{
    let wanted = relative.to_ascii_lowercase();
    return [&finding.title, &finding.detail]
        .into_iter()
        .chain(&finding.evidence)
        .any(|text| return text.to_ascii_lowercase().contains(&wanted));
}
