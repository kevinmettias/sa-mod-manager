//! Reads a trace file, checks its size and validates it, then orders its events into a digested `ReplayTrace`.

use super::event_extraction::extract_events;
use super::digest::replay_digest;
use super::jsonl_stream::canonical_event;
use super::super::artifact_inspect::{
    trace_value_from_bytes, validate_trace_value,
};
use super::{Path, ReplayTrace, AppError, ErrorContext, fs, ReplayEvent};

const BYTES_PER_MIB: u64 = 1024 * 1024;

const NANOS_PER_MILLI: u128 = 1_000_000;

const MAX_REPLAY_TRACE_BYTES: u64 = 64 * 1024 * 1024;

/// Read, validate and order a trace. The input is never modified.
pub(crate) fn read_replay_trace(path: &Path) -> Result<ReplayTrace, AppError>
{
    let metadata = fs::metadata(path)
        .with_context(|| format!("read trace metadata {}", path.display()))?;
    if metadata.len() > MAX_REPLAY_TRACE_BYTES
    {
        return Err(AppError::Usage(format!(
            "trace {} is larger than the {} MiB replay bound",
            path.display(),
            MAX_REPLAY_TRACE_BYTES / BYTES_PER_MIB
        )));
    }
    let bytes = fs::read(path).with_context(|| format!("read trace {}", path.display()))?;
    let mut notes = Vec::new();
    let value = trace_value_from_bytes(&bytes, &mut notes).ok_or_else(|| {
        AppError::Usage(format!(
            "trace {} is not valid JSON/TOML: {}",
            path.display(),
            notes.join("; ")
        ))
    })?;
    let summary = validate_trace_value(&value, &mut notes).ok_or_else(|| {
        AppError::Usage(format!(
            "trace {} does not satisfy the canonical InputTrace contract: {}",
            path.display(),
            notes.join("; ")
        ))
    })?;
    let mut events = extract_events(&value);
    // Per-stream chronological checks happen during validation; streams are
    // independent, so a merged replay orders them by their recorded instant.
    events.sort_by(|left, right| {
        left.at_nanos()
            .cmp(&right.at_nanos())
            .then_with(|| left.kind.rank().cmp(&right.kind.rank()))
            .then_with(|| canonical_event(left).cmp(&canonical_event(right)))
    });
    let duration_nanos = events
        .iter()
        .map(ReplayEvent::at_nanos)
        .max()
        .unwrap_or(0);
    let digest = replay_digest(&summary.profile, &events);
    return Ok(ReplayTrace {
        path: path.display().to_string(),
        profile: summary.profile,
        events,
        duration_millis: (duration_nanos / NANOS_PER_MILLI) as u64,
        digest,
    });
}
