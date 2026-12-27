//! The consumer trait for the ordered stream and the loop that feeds a sink.

use super::{ReplayEvent, AppError, ReplayTrace};

/// A consumer of the ordered stream. A test double, a JSONL writer or an
/// external runner can implement this without knowing the trace format.
pub(crate) trait ReplaySink
{
    fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>;
}

pub(crate) fn replay_into(
    trace: &ReplayTrace,
    sink: &mut dyn ReplaySink,
) -> Result<(), AppError>
{
    for event in &trace.events
    {
        sink.apply(event)?;
    }
    return Ok(());
}
