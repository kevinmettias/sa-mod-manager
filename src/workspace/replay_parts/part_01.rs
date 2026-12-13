use crate::prelude::*;

/// On-disk event-kind codes.
const EVENT_KIND_TRIGGER: u8 = 2;
const EVENT_KIND_POINTER: u8 = 3;
const EVENT_KIND_CLICK: u8 = 4;
const BYTES_PER_MIB: u64 = 1024 * 1024;
const NANOS_PER_MILLI: u128 = 1_000_000;
/// `sha256:` plus a 64-character hex digest.
const SHA256_LABELED_HEX_BYTES: usize = 71;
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
            Self::Trigger { .. } => EVENT_KIND_TRIGGER,
            Self::Pointer { .. } => EVENT_KIND_POINTER,
            Self::Click { .. } => EVENT_KIND_CLICK,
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
    /// The final modeled input state when `--simulate` consumed the stream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) simulated: Option<ReplayInputState>,
}

/// One stick's latest position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct ReplayStick
{
    pub(crate) horizontal: f64,
    pub(crate) vertical: f64,
}

/// The latest pointer position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct ReplayPoint
{
    pub(crate) x: f64,
    pub(crate) y: f64,
}

/// The input state a replay leaves behind.
///
/// This is the manager's whole execution model: no game receives the events,
/// but every event is applied to one deterministic state, so a caller can see
/// what the trace would have held down and where its axes ended. An arrival
/// whose token does not say whether it was pressed or released stays visible
/// as an unresolved count rather than being guessed.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ReplayInputState
{
    pub(crate) events: usize,
    pub(crate) held: BTreeSet<String>,
    pub(crate) sticks: BTreeMap<String, ReplayStick>,
    pub(crate) triggers: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pointer: Option<ReplayPoint>,
    pub(crate) clicks: u64,
    pub(crate) unresolved_arrivals: u64,
}

impl ReplayInputState
{
    fn apply(&mut self, event: &ReplayEvent)
    {
        self.events += 1;
        match &event.kind
        {
            ReplayEventKind::Arrival { token } => self.apply_arrival(token),
            ReplayEventKind::Stick {
                side,
                horizontal,
                vertical,
            } =>
            {
                self.sticks.insert(
                    side.clone(),
                    ReplayStick {
                        horizontal: *horizontal,
                        vertical: *vertical,
                    },
                );
            }
            ReplayEventKind::Trigger { trigger, depth } =>
            {
                self.triggers.insert(trigger.clone(), *depth);
            }
            ReplayEventKind::Pointer { x, y } =>
            {
                self.pointer = Some(ReplayPoint { x: *x, y: *y });
            }
            ReplayEventKind::Click { .. } => self.clicks += 1,
        }
    }

    /// Apply a canonical arrival token. A token the shape does not resolve to a
    /// press or a release is counted, never guessed.
    fn apply_arrival(&mut self, token: &str)
    {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(token)
        else
        {
            self.unresolved_arrivals += 1;
            return;
        };
        let Some(object) = value.as_object()
        else
        {
            self.unresolved_arrivals += 1;
            return;
        };
        let phase = object
            .get("phase")
            .and_then(serde_json::Value::as_str)
            .map(str::to_ascii_lowercase);
        let name = object
            .keys()
            .find(|key| return key.as_str() != "phase" && key.as_str() != "origin");
        match (phase.as_deref(), name)
        {
            (Some("pressed"), Some(name)) =>
            {
                self.held.insert(name.clone());
            }
            (Some("released"), Some(name)) =>
            {
                self.held.remove(name);
            }
            _ => self.unresolved_arrivals += 1,
        }
    }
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
    let mut hex = String::with_capacity(SHA256_LABELED_HEX_BYTES);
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

fn canonical_event(event: &ReplayEvent) -> String
{
    return serde_json::to_string(event).unwrap_or_default();
}
