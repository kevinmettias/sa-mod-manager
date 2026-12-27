//! The replay summary: event counts per kind, the digest and the derived output.

use super::{Serialize, ReplayInputState, ReplayTrace, Path, ReplayEventKind};

#[derive(Clone, Debug, Default, Serialize)]
pub struct ReplayReport
{
    pub path: String,
    pub profile: String,
    pub events: usize,
    pub duration_millis: u64,
    pub digest: String,
    pub arrivals: usize,
    pub sticks: usize,
    pub triggers: usize,
    pub pointers: usize,
    pub clicks: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// The final modeled input state when `--simulate` consumed the stream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulated: Option<ReplayInputState>,
}

pub fn replay_report(
    trace: &ReplayTrace,
    output: Option<&Path>,
    simulated: Option<ReplayInputState>,
) -> ReplayReport
{
    let mut report = ReplayReport {
        path: trace.path.clone(),
        profile: trace.profile.clone(),
        events: trace.events.len(),
        duration_millis: trace.duration_millis,
        digest: trace.digest.clone(),
        output: output.map(|path| path.display().to_string()),
        simulated,
        ..Default::default()
    };
    for event in &trace.events
    {
        match &event.kind
        {
            ReplayEventKind::Arrival { .. } => report.arrivals = report.arrivals.saturating_add(1),
            ReplayEventKind::Stick { .. } => report.sticks = report.sticks.saturating_add(1),
            ReplayEventKind::Trigger { .. } => report.triggers = report.triggers.saturating_add(1),
            ReplayEventKind::Pointer { .. } => report.pointers = report.pointers.saturating_add(1),
            ReplayEventKind::Click { .. } => report.clicks = report.clicks.saturating_add(1),
        }
    }
    return report;
}
