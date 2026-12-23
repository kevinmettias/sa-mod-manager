//! Summaries of script-loader log files beside a game executable: which logs
//! exist, how large they are, and the error lines worth surfacing.

use serde::Serialize;
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::io::Read;
use std::path::Path;

/// Largest script-loader log read for a summary.
const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;
/// Error lines kept as evidence; the full logs stay on disk.
const ERROR_EVIDENCE_LINES: usize = 5;

#[derive(Clone, Debug, Serialize)]
pub struct ScriptLogFile
{
    pub name: String,
    pub path: String,
    pub lines: usize,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ScriptLogSummary
{
    pub files: Vec<ScriptLogFile>,
    /// Lines mentioning an error, failure or exception across all logs.
    pub error_lines: usize,
    /// Up to `ERROR_EVIDENCE_LINES` of those lines, prefixed with the log name.
    pub evidence: Vec<String>,
}

/// Summarize script-loader logs beside a game executable. Missing logs are
/// simply absent; names are fixed by the caller, so a log written elsewhere
/// is not guessed at.
pub fn collect_script_log_summary(game_root: &Path, names: &[&str]) -> ScriptLogSummary
{
    let mut summary = ScriptLogSummary::default();
    for name in names
    {
        let path = game_root.join(name);
        if !fs::is_file(&path)
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_LOG_BYTES) else
        {
            continue;
        };
        let bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        collect_log_errors(name, &text, &mut summary);
        summary.files.push(ScriptLogFile {
            name: name.to_string(),
            path: path.display().to_string(),
            lines: text.lines().count(),
            bytes,
        });
    }
    return summary;
}

fn read_capped(path: &Path, max_bytes: u64) -> Result<String, std::io::Error>
{
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes
    {
        return Err(std::io::Error::other("script log exceeds size limit"));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| std::io::Error::other("script log is not valid UTF-8"))?;
    return Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string());
}

fn collect_log_errors(name: &str, text: &str, summary: &mut ScriptLogSummary)
{
    for line in text.lines()
    {
        let lower = line.to_ascii_lowercase();
        if !(lower.contains("error")
            || lower.contains("failed")
            || lower.contains("exception"))
        {
            continue;
        }
        summary.error_lines = summary.error_lines.saturating_add(1);
        if summary.evidence.len() < ERROR_EVIDENCE_LINES
        {
            summary.evidence.push(format!("{name}: {}", line.trim()));
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const SAMPLE_LOG_COUNT: usize = 2;

    #[test]
    fn summarizes_script_logs_and_keeps_error_evidence()
    {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-script-logs-{}-{nanos}",
            std::process::id()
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
        let names = ["ScriptHook.log", "ScriptHookDotNet.log", "asiloader.log"];
        let summary = collect_script_log_summary(&root, &names);
        assert_eq!(summary.files.len(), SAMPLE_LOG_COUNT);
        assert_eq!(summary.error_lines, SAMPLE_LOG_COUNT);
        assert!(summary.evidence.iter().any(|line| line.contains("plugin failed")));
        assert!(summary.evidence.iter().any(|line| line.contains("MyScript")));
        let _ = fs::remove_dir_all(&root);
    }
}
