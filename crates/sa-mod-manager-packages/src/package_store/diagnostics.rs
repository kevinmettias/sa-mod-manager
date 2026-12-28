//! `diagnostics.toml`: the logs a game and its loaders write, and what to look for in them.

use super::{
    BootstrapCheckSpec, CHECK_FIELDS, KnownFields, LoadedPackage, parse_checks_table,
    parse_known_fields, provider_files, required_text, validate_relative_destination,
};
use crate::model::Severity;
use crate::prelude::*;

/// A log file the package's game writes and a substring that marks a problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DiagnosticsLogSpec
{
    pub id: String,
    pub label: String,
    pub path: String,
    pub contains: String,
    // typed-selection: severity
    pub severity: Severity,
}

/// A runtime log a failed run's tail explains, with how many trailing lines to
/// keep. Declared by `diagnostics.toml` so last-run tails come from package
/// data rather than a compiled per-game table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RuntimeLogSpec
{
    pub path: String,
    pub lines: usize,
}

/// A line a loader's log writes on every healthy run, which reads like a
/// warning but is not one, and why. The manager keeps such a line out of the
/// warnings it shows after a run and lists it apart with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExpectedLogLineSpec
{
    /// The log, relative to the game folder, that writes the line.
    pub log: String,
    /// Text the line contains.
    pub contains: String,
    /// Why the line is expected, in words for the person playing.
    pub why: String,
}

/// Health checks and log findings a package declares for its game root;
/// `doctor` reports missing required checks as errors and optional ones as
/// warnings, and log matches at the declared severity. `runtime_logs` names
/// the loader/script-hook logs whose tails `last-run` prints. `provider_files`
/// names runtime files, as alternatives of each other, that the package's
/// doctor wants to know an imported provider of. `expected_lines` names the
/// lines a loader's log writes on every healthy run.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DiagnosticsSpec
{
    pub checks: Vec<BootstrapCheckSpec>,
    pub logs: Vec<DiagnosticsLogSpec>,
    pub runtime_logs: Vec<RuntimeLogSpec>,
    pub provider_files: Vec<Vec<String>>,
    pub expected_lines: Vec<ExpectedLogLineSpec>,
}

pub(super) fn merge_diagnostics_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.diagnostics.is_some();
    let mut spec = resolved.diagnostics.take().unwrap_or_default();
    let mut check_ids: BTreeSet<String> = spec.checks.iter().map(|item| item.id.clone()).collect();
    let mut log_ids: BTreeSet<String> = spec.logs.iter().map(|item| item.id.clone()).collect();
    let mut runtime_paths: BTreeSet<String> =
        spec.runtime_logs.iter().map(|item| item.path.clone()).collect();
    for dependency in dependencies
    {
        let Some(diagnostics) = &dependency.diagnostics else
        {
            continue;
        };
        for check in &diagnostics.checks
        {
            if check_ids.insert(check.id.clone())
            {
                spec.checks.push(check.clone());
            }
        }
        for log in &diagnostics.logs
        {
            if log_ids.insert(log.id.clone())
            {
                spec.logs.push(log.clone());
            }
        }
        for runtime_log in &diagnostics.runtime_logs
        {
            if runtime_paths.insert(runtime_log.path.clone())
            {
                spec.runtime_logs.push(runtime_log.clone());
            }
        }
        for names in &diagnostics.provider_files
        {
            if !spec.provider_files.contains(names)
            {
                spec.provider_files.push(names.clone());
            }
        }
        for line in &diagnostics.expected_lines
        {
            if !spec
                .expected_lines
                .iter()
                .any(|known| return known.log == line.log && known.contains == line.contains)
            {
                spec.expected_lines.push(line.clone());
            }
        }
    }
    resolved.diagnostics = (declared
        || !spec.checks.is_empty()
        || !spec.logs.is_empty()
        || !spec.runtime_logs.is_empty()
        || !spec.provider_files.is_empty()
        || !spec.expected_lines.is_empty())
    .then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["check", "log", "runtime_log", "provider_file", "expected_line"]),
    ("check", CHECK_FIELDS),
    ("log", &["id", "label", "path", "contains", "severity"]),
    ("runtime_log", &["path", "lines"]),
    ("provider_file", &["names"]),
    ("expected_line", &["log", "contains", "why"]),
];

pub(super) fn parse_diagnostics_spec(path: &Path) -> Result<DiagnosticsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let checks = if root.contains_key("check")
    {
        parse_checks_table(&root, path)?
    }
    else
    {
        Vec::new()
    };
    let logs = match root.get("log").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            let mut logs = Vec::with_capacity(entries.len());
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a log that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                PackageId::parse(&id).map_err(|reason| format!("log id: {reason}"))?;
                if !seen.insert(id.clone())
                {
                    return Err(format!("log `{id}` is declared twice"));
                }
                let label = required_text(table, "label")?.to_string();
                let log_path = required_text(table, "path")?.to_string();
                validate_relative_destination("log", &log_path)?;
                if log_path.trim_matches('/').is_empty() || log_path.trim_matches('/') == "."
                {
                    return Err(format!("log `{id}` path must name a file"));
                }
                let contains = required_text(table, "contains")?.to_string();
                let severity_text = table
                    .get("severity")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("warning");
                let Some(severity) = Severity::from_id(severity_text.trim()) else
                {
                    return Err(format!(
                        "log `{id}` severity `{severity_text}` must be error, warning or info"
                    ));
                };
                logs.push(DiagnosticsLogSpec {
                    id,
                    label,
                    path: log_path.replace('\\', "/"),
                    contains,
                    severity,
                });
            }
            logs
        }
        None => Vec::new(),
    };
    let runtime_logs = match root.get("runtime_log").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut runtime_logs = Vec::with_capacity(entries.len());
            let mut seen_runtime_logs: BTreeSet<String> = BTreeSet::new();
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a runtime_log that is not a table", path.display()));
                };
                let log_path = required_text(table, "path")?.to_string();
                validate_relative_destination("runtime log", &log_path)?;
                if log_path.trim_matches('/').is_empty() || log_path.trim_matches('/') == "."
                {
                    return Err(format!("runtime log path must name a file"));
                }
                let normalized_path = log_path.replace('\\', "/");
                if !seen_runtime_logs.insert(normalized_path.clone())
                {
                    return Err(format!(
                        "{} runtime_log path `{normalized_path}` is declared more than once",
                        path.display()
                    ));
                }
                let lines = match table.get("lines")
                {
                    Some(value) => value
                        .as_integer()
                        .and_then(|count| usize::try_from(count).ok())
                        .filter(|count| (1..=1000).contains(count))
                        .ok_or_else(|| {
                            format!("runtime log lines for `{log_path}` must be between 1 and 1000")
                        })?,
                    None => 30,
                };
                runtime_logs.push(RuntimeLogSpec {
                    path: log_path.replace('\\', "/"),
                    lines,
                });
            }
            runtime_logs
        }
        None => Vec::new(),
    };
    let provider_files = provider_files::parse(path, &root)?;
    let expected_lines = parse_expected_lines(path, &root)?;
    if checks.is_empty()
        && logs.is_empty()
        && runtime_logs.is_empty()
        && provider_files.is_empty()
        && expected_lines.is_empty()
    {
        return Err(format!(
            "{} declares no checks, logs, runtime logs, provider files or expected lines",
            path.display()
        ));
    }
    return Ok(DiagnosticsSpec {
        checks,
        logs,
        runtime_logs,
        provider_files,
        expected_lines,
    });
}

fn parse_expected_lines(path: &Path, root: &toml::Table) -> Result<Vec<ExpectedLogLineSpec>, String>
{
    let Some(entries) = root.get("expected_line").and_then(toml::Value::as_array) else
    {
        return Ok(Vec::new());
    };
    let mut lines: Vec<ExpectedLogLineSpec> = Vec::with_capacity(entries.len());
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has an expected_line that is not a table", path.display()));
        };
        let log = required_text(table, "log")?.replace('\\', "/");
        validate_relative_destination("expected line log", &log)?;
        if log.trim_matches('/').is_empty() || log.trim_matches('/') == "."
        {
            return Err("expected line log must name a file".to_string());
        }
        let contains = required_text(table, "contains")?.to_string();
        if contains.trim().is_empty()
        {
            return Err(format!("expected line for `{log}` has empty `contains`"));
        }
        let why = required_text(table, "why")?.trim().to_string();
        if why.is_empty()
        {
            return Err(format!("expected line `{contains}` must say why it is expected"));
        }
        if lines.iter().any(|known| return known.log == log && known.contains == contains)
        {
            return Err(format!("expected line `{contains}` in `{log}` is declared twice"));
        }
        lines.push(ExpectedLogLineSpec { log, contains, why });
    }
    return Ok(lines);
}
