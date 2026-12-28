//! Findings from the Juiced patch's own logs.

use crate::files::collect_files_recursive;
use crate::finding::{Finding, FindingDraft, Severity};
use crate::saints_row::SaintsRowContext;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// How many sample error lines one finding keeps as evidence.
const PROVIDER_SAMPLE_LIMIT: usize = 3;

/// Juiced appends to `Juiced/logs/`; placeholder files there have no extension.
/// Real logs are scanned for error/failure/exception lines so a failing
/// `Mods/<folder>` entry is visible without digging through the files.
pub(crate) fn collect_saints_row_juiced_log_findings(
    context: &SaintsRowContext<'_>,
    findings: &mut Vec<Finding>,
)
{
    let game_root = context.game_root;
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
        let Ok(text) = (context.read_capped)(file, context.max_log_tail_bytes) else
        {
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
    .fact("Juiced logs", log_files.len().to_string())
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
pub(crate) fn collect_juiced_errors(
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
        *error_lines = error_lines.saturating_add(1);
        if evidence.len() < PROVIDER_SAMPLE_LIMIT
        {
            let name = file.file_name().and_then(OsStr::to_str).unwrap_or("log");
            evidence.push(format!("{name}: {}", line.trim()));
        }
    }
}
