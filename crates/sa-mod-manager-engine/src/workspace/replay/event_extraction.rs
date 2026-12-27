//! Turns a validated trace's sample streams into unordered replay events.

use super::super::artifact_inspect::duration_nanos;
use super::{ReplayEvent, ReplayEventKind};

pub(super) fn extract_events(value: &serde_json::Value) -> Vec<ReplayEvent>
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

pub(super) fn compact_value(value: &serde_json::Value) -> String
{
    if let Some(text) = value.as_str()
    {
        return text.to_string();
    }
    return serde_json::to_string(value).unwrap_or_default();
}
