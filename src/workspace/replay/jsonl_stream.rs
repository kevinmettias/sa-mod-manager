//! The canonical JSONL line form of an event and the writer for a derived replay stream.

use super::{ReplayTrace, Path, AppError, ErrorContext, write_text_atomic, ReplayEvent};

/// Write a derived JSONL replay stream. The source trace is never modified and
/// an existing output is refused rather than overwritten.
pub(crate) fn write_replay_jsonl(
    trace: &ReplayTrace,
    output: &Path,
) -> Result<(), AppError>
{
    if output.exists()
    {
        return Err(AppError::Usage(format!(
            "replay output {} already exists; choose a new derived file",
            output.display()
        )));
    }
    let mut text = String::new();
    for event in &trace.events
    {
        text.push_str(&canonical_event(event));
        text.push('\n');
    }
    write_text_atomic(output, &text)
        .with_context(|| format!("write replay stream {}", output.display()))?;
    return Ok(());
}

pub(super) fn canonical_event(event: &ReplayEvent) -> String
{
    return serde_json::to_string(event).unwrap_or_default();
}
