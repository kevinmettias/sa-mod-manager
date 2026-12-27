//! A deterministic consumer for canonical Input Lab / XVPE traces.
//!
//! The manager does not inject input into a game. It does turn a validated
//! `InputTrace` into an ordered replay stream a host or an external runner can
//! consume, and records the trace's identity so the execution can be attached
//! to an experiment. The same bytes always produce the same event order and a
//! stable digest.
use crate::prelude::*;

mod event_extraction;
mod digest;
mod jsonl_stream;
mod report;
mod sink;
mod simulation;
mod trace_reading;

pub use self::jsonl_stream::write_replay_jsonl;
use self::jsonl_stream::canonical_event;
pub use self::report::replay_report;
pub(crate) use self::sink::{ReplaySink, replay_into};
pub use self::simulation::simulate_replay;
pub(crate) use self::simulation::ReplayInputState;
pub use self::trace_reading::read_replay_trace;
#[cfg(test)]
pub(crate) use self::simulation::{ReplayPoint, ReplayStick};

/// On-disk event-kind codes.
const EVENT_KIND_TRIGGER: u8 = 2;
const EVENT_KIND_POINTER: u8 = 3;
const EVENT_KIND_CLICK: u8 = 4;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ReplayEventKind
{
    Arrival { token: String },
    Stick {
        side: String,
        horizontal: f64,
        vertical: f64,
    },
    Trigger { trigger: String, depth: f64 },
    Pointer { x: f64, y: f64 },
    Click { payload: String },
}

impl ReplayEventKind
{
    fn rank(&self) -> u8
    {
        return match self
        {
            Self::Arrival { .. } => 0,
            Self::Stick { .. } => 1,
            Self::Trigger { .. } => EVENT_KIND_TRIGGER,
            Self::Pointer { .. } => EVENT_KIND_POINTER,
            Self::Click { .. } => EVENT_KIND_CLICK,
        };
    }

    /// Stable label for reports and host diagnostics.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn label(&self) -> &'static str
    {
        return match self
        {
            Self::Arrival { .. } => "arrival",
            Self::Stick { .. } => "stick",
            Self::Trigger { .. } => "trigger",
            Self::Pointer { .. } => "pointer",
            Self::Click { .. } => "click",
        };
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReplayEvent
{
    /// Nanoseconds since the trace's zero, in canonical decimal-string form.
    pub at: String,
    #[serde(flatten)]
    /// What the replayed event changed.
    pub kind: ReplayEventKind,
}

impl ReplayEvent
{
    pub(crate) fn at_nanos(&self) -> u128
    {
        return self.at.parse::<u128>().unwrap_or(0);
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ReplayTrace
{
    pub path: String,
    pub profile: String,
    pub events: Vec<ReplayEvent>,
    pub duration_millis: u64,
    /// SHA-256 over the profile and the canonical ordered event lines.
    pub digest: String,
}

#[cfg(test)]
mod tests;
