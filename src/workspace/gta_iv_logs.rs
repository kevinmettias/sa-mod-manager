// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// The GTA IV adapter reads three runtime logs.
#[cfg(test)]
const LOG_NAME_COUNT: usize = 3;
/// Fixture values: the log summary under judgment is what this names.
#[cfg(test)]
const SAMPLE_LOG_COUNT: usize = 2;

/// GTA IV script loaders append to logs beside the executable. Reading them is
/// the cheapest way to see which script failed, because the game itself usually
/// dies without a message.
const MAX_GTA_IV_LOG_BYTES: u64 = 4 * 1024 * 1024;
/// Error lines kept as evidence; the full logs stay on disk.
const ERROR_EVIDENCE_LINES: usize = 5;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GtaIvLogFile
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) lines: usize,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct GtaIvLogSummary
{
    pub(crate) files: Vec<GtaIvLogFile>,
    /// Lines mentioning an error, failure or exception across all logs.
    pub(crate) error_lines: usize,
    /// Up to `ERROR_EVIDENCE_LINES` of those lines, prefixed with the log name.
    pub(crate) evidence: Vec<String>,
}

/// Summarize script-loader logs beside a GTA executable. Missing logs are simply
/// absent; names are fixed per adapter, so a log written elsewhere is not guessed
/// at.
pub(crate) fn collect_scripthook_log_summary(
    game_root: &Path,
    names: &[&str],
) -> GtaIvLogSummary
{
    let mut summary = GtaIvLogSummary::default();
    for name in names
    {
        let path = game_root.join(name);
        if !path.is_file()
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_GTA_IV_LOG_BYTES) else {
            continue;
        };
        let bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        collect_log_errors(name, &text, &mut summary);
        summary.files.push(GtaIvLogFile {
            name: name.to_string(),
            path: path.display().to_string(),
            lines: text.lines().count(),
            bytes,
        });
    }
    return summary;
}

/// Count and sample error lines from one loader log.
fn collect_log_errors(name: &str, text: &str, summary: &mut GtaIvLogSummary)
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
        summary.error_lines = summary.error_lines.saturating_add(1);
        if summary.evidence.len() < ERROR_EVIDENCE_LINES
        {
            summary
                .evidence
                .push(format!("{name}: {}", line.trim()));
        }
    }
}

/// Summarize the ScriptHook / ScriptHookDotNet / ASI-loader logs beside the GTA
/// IV executable. Kept as a named helper for the module tests.
#[cfg(test)]
fn gta_iv_log_names() -> [&'static str; LOG_NAME_COUNT]
{
    return ["ScriptHook.log", "ScriptHookDotNet.log", "asiloader.log"];
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn summarizes_gta_iv_script_logs_and_keeps_error_evidence()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-logs-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(
            root.join("ScriptHook.log"),
            "Loaded SimpleTrainer.asi\nError: plugin failed to load\n",
        )
        .expect("write fixture");
        fs::write(
            root.join("ScriptHookDotNet.log"),
            "Loaded scripts\nException: NullReferenceException in MyScript\n",
        )
        .expect("write fixture");

        let summary = collect_scripthook_log_summary(&root, &gta_iv_log_names());
        assert_eq!(summary.files.len(), SAMPLE_LOG_COUNT);
        assert_eq!(summary.error_lines, SAMPLE_LOG_COUNT);
        assert!(summary
            .evidence
            .iter()
            .any(|line| line.contains("plugin failed")));
        assert!(summary
            .evidence
            .iter()
            .any(|line| line.contains("MyScript")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
