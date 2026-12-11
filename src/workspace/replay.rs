//! A deterministic consumer for canonical Input Lab / XVPE traces.
//!
//! The manager does not inject input into a game. It does turn a validated
//! `InputTrace` into an ordered replay stream a host or an external runner can
//! consume, and records the trace's identity so the execution can be attached
//! to an experiment. The same bytes always produce the same event order and a
//! stable digest.

use crate::prelude::*;
use sha2::{Digest, Sha256};
use super::artifact_inspect::{
    duration_nanos, trace_value_from_bytes, validate_trace_value,
};

const MAX_REPLAY_TRACE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub(crate) enum ReplayEventKind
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
            Self::Trigger { .. } => 2,
            Self::Pointer { .. } => 3,
            Self::Click { .. } => 4,
        };
    }

    /// Stable label for reports and host diagnostics.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn label(&self) -> &'static str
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
pub(crate) struct ReplayEvent
{
    /// Nanoseconds since the trace's zero, in canonical decimal-string form.
    pub at: String,
    #[serde(flatten)]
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
pub(crate) struct ReplayTrace
{
    pub(crate) path: String,
    pub(crate) profile: String,
    pub(crate) events: Vec<ReplayEvent>,
    pub(crate) duration_millis: u64,
    /// SHA-256 over the profile and the canonical ordered event lines.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ReplayReport
{
    pub(crate) path: String,
    pub(crate) profile: String,
    pub(crate) events: usize,
    pub(crate) duration_millis: u64,
    pub(crate) digest: String,
    pub(crate) arrivals: usize,
    pub(crate) sticks: usize,
    pub(crate) triggers: usize,
    pub(crate) pointers: usize,
    pub(crate) clicks: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) output: Option<String>,
}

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
            MAX_REPLAY_TRACE_BYTES / (1024 * 1024)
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
        duration_millis: (duration_nanos / 1_000_000) as u64,
        digest,
    });
}

fn extract_events(value: &serde_json::Value) -> Vec<ReplayEvent>
{
    let Some(object) = value.as_object()
    else
    {
        return Vec::new();
    };
    let samples = |name: &str| {
        return object
            .get(name)
            .and_then(serde_json::Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
    };
    let mut events = Vec::new();
    for arrival in samples("arrivals")
    {
        if let (Some(token), Some(at)) = (arrival.get("token"), arrival.get("at"))
            && let Some(nanos) = duration_nanos(at)
        {
            events.push(ReplayEvent {
                at: nanos.to_string(),
                kind: ReplayEventKind::Arrival {
                    token: compact_value(token),
                },
            });
        }
    }
    for sample in samples("sticks")
    {
        let (Some(side), Some(horizontal), Some(vertical), Some(at)) = (
            sample.get("side"),
            sample.get("horizontal").and_then(serde_json::Value::as_f64),
            sample.get("vertical").and_then(serde_json::Value::as_f64),
            sample.get("at"),
        )
        else
        {
            continue;
        };
        if let Some(nanos) = duration_nanos(at)
        {
            events.push(ReplayEvent {
                at: nanos.to_string(),
                kind: ReplayEventKind::Stick {
                    side: compact_value(side),
                    horizontal,
                    vertical,
                },
            });
        }
    }
    for sample in samples("triggers")
    {
        let (Some(trigger), Some(depth), Some(at)) = (
            sample.get("trigger"),
            sample.get("depth").and_then(serde_json::Value::as_f64),
            sample.get("at"),
        )
        else
        {
            continue;
        };
        if let Some(nanos) = duration_nanos(at)
        {
            events.push(ReplayEvent {
                at: nanos.to_string(),
                kind: ReplayEventKind::Trigger {
                    trigger: compact_value(trigger),
                    depth,
                },
            });
        }
    }
    for sample in samples("pointers")
    {
        let (Some(x), Some(y), Some(at)) = (
            sample.get("x").and_then(serde_json::Value::as_f64),
            sample.get("y").and_then(serde_json::Value::as_f64),
            sample.get("at"),
        )
        else
        {
            continue;
        };
        if let Some(nanos) = duration_nanos(at)
        {
            events.push(ReplayEvent {
                at: nanos.to_string(),
                kind: ReplayEventKind::Pointer { x, y },
            });
        }
    }
    for click in samples("clicks")
    {
        let payload = click
            .as_object()
            .and_then(|object| object.values().next())
            .and_then(serde_json::Value::as_object)
            .or_else(|| click.as_object());
        let Some(payload) = payload
        else
        {
            continue;
        };
        if let Some(nanos) = payload.get("at").and_then(duration_nanos)
        {
            events.push(ReplayEvent {
                at: nanos.to_string(),
                kind: ReplayEventKind::Click {
                    payload: compact_value(click),
                },
            });
        }
    }
    return events;
}

fn compact_value(value: &serde_json::Value) -> String
{
    if let Some(text) = value.as_str()
    {
        return text.to_string();
    }
    return serde_json::to_string(value).unwrap_or_default();
}

fn canonical_event(event: &ReplayEvent) -> String
{
    return serde_json::to_string(event).unwrap_or_default();
}

fn replay_digest(profile: &str, events: &[ReplayEvent]) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(b"sa-mod-manager replay v1\n");
    hasher.update(profile.as_bytes());
    hasher.update(b"\n");
    for event in events
    {
        hasher.update(canonical_event(event).as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(71);
    hex.push_str("sha256:");
    for byte in digest
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return hex;
}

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

pub(crate) fn replay_report(trace: &ReplayTrace, output: Option<&Path>) -> ReplayReport
{
    let mut report = ReplayReport {
        path: trace.path.clone(),
        profile: trace.profile.clone(),
        events: trace.events.len(),
        duration_millis: trace.duration_millis,
        digest: trace.digest.clone(),
        output: output.map(|path| path.display().to_string()),
        ..Default::default()
    };
    for event in &trace.events
    {
        match &event.kind
        {
            ReplayEventKind::Arrival { .. } => report.arrivals += 1,
            ReplayEventKind::Stick { .. } => report.sticks += 1,
            ReplayEventKind::Trigger { .. } => report.triggers += 1,
            ReplayEventKind::Pointer { .. } => report.pointers += 1,
            ReplayEventKind::Click { .. } => report.clicks += 1,
        }
    }
    return report;
}

/// A consumer of the ordered stream. A test double, a JSONL writer or an
/// external runner can implement this without knowing the trace format.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) trait ReplaySink
{
    fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>;
}

#[cfg_attr(not(test), allow(dead_code))]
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn orders_interleaved_streams_and_produces_a_stable_digest()
    {
        let root = fixture("order");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{
                "profile": "pad",
                "arrivals": [
                    {"token": "start", "at": "0"},
                    {"token": "jump", "at": "2000000000"}
                ],
                "sticks": [{"side": "Left", "horizontal": 0.5, "vertical": -0.25, "at": "1000000000"}],
                "triggers": [{"trigger": "RightTrigger", "depth": 0.8, "at": "500000000"}],
                "pointers": [{"x": 10.0, "y": 20.0, "at": "1500000000"}],
                "clicks": [{"Left": {"at": "2500000000"}}]
            }"#,
        )
        .expect("write trace");
        let replay = read_replay_trace(&trace).expect("read replay");
        assert_eq!(replay.events.len(), 6);
        let labels: Vec<&str> = replay.events.iter().map(|event| event.kind.label()).collect();
        assert_eq!(
            labels,
            ["arrival", "trigger", "stick", "pointer", "arrival", "click"]
        );
        assert_eq!(replay.duration_millis, 2500);
        let again = read_replay_trace(&trace).expect("read again");
        assert_eq!(replay.digest, again.digest);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_non_chronological_stream_is_refused()
    {
        let root = fixture("backwards");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{"profile":"pad","arrivals":[{"token":"a","at":"2"},{"token":"b","at":"1"}]}"#,
        )
        .expect("write trace");
        let error = read_replay_trace(&trace).expect_err("backwards trace is refused");
        assert!(error.to_string().contains("backwards") || error.to_string().contains("chronological"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_sink_receives_every_event_in_order()
    {
        struct Collect(Vec<String>);
        impl ReplaySink for Collect
        {
            fn apply(&mut self, event: &ReplayEvent) -> Result<(), AppError>
            {
                self.0.push(event.kind.label().to_string());
                return Ok(());
            }
        }
        let root = fixture("sink");
        let trace = root.join("trace.json");
        fs::write(
            &trace,
            r#"{"profile":"pad","arrivals":[{"token":"a","at":"0"}],"pointers":[{"x":1.0,"y":2.0,"at":"1"}]}"#,
        )
        .expect("write trace");
        let replay = read_replay_trace(&trace).expect("read replay");
        let mut sink = Collect(Vec::new());
        replay_into(&replay, &mut sink).expect("replay");
        assert_eq!(sink.0, ["arrival", "pointer"]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-replay-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).expect("remove old fixture");
        }
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }
}
