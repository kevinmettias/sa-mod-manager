//! Parsing and validation of an Input Lab / XVPE capture trace against the canonical `InputTrace` wire shape.

use super::Serialize;

/// Nanosecond scales used by recorded-input timestamps.
pub(super) const NANOS_PER_SECOND: u64 = 1_000_000_000;

pub(super) const NANOS_PER_MILLI: u64 = 1_000_000;

/// File signatures the inspector recognizes.
pub(super) const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

#[derive(Clone, Debug, Serialize)]
pub(crate) struct InputTraceSummary
{
    pub(crate) profile: String,
    pub(crate) arrivals: usize,
    pub(crate) sticks: usize,
    pub(crate) triggers: usize,
    pub(crate) pointers: usize,
    pub(crate) clicks: usize,
    /// Wall span of the last stamped event, when any event carries a stamp.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) duration_millis: Option<u64>,
}

pub(super) fn is_trace_format(format: Option<&str>) -> bool
{
    return matches!(
        format,
        Some("input-trace" | "xvpe-input-trace" | "trainer-trace" | "input-trace-toml"
            | "input-trace-json")
    );
}

pub(crate) fn duration_nanos(value: &serde_json::Value) -> Option<u128>
{
    if let Some(text) = value.as_str()
    {
        // XVPE's serializer writes a Duration as its whole nanosecond count and
        // its TOML backend writes that 128-bit value as a string, so the
        // canonical wire form is a decimal string.
        return text.trim().parse::<u128>().ok();
    }
    if let Some(object) = value.as_object()
    {
        let secs = object.get("secs")?.as_u64()?;
        let nanos = object
            .get("nanos")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if nanos >= NANOS_PER_SECOND
        {
            return None;
        }
        return u128::from(secs)
            .checked_mul(u128::from(NANOS_PER_SECOND))?
            .checked_add(u128::from(nanos));
    }
    // A bare integer is accepted as nanoseconds; XVPE's own serializer writes
    // the `{secs, nanos}` table, and the note below records the leniency.
    if let Some(nanos) = value.as_u64()
    {
        return Some(u128::from(nanos));
    }
    return None;
}

pub(super) fn profile_label(value: &serde_json::Value) -> Option<String>
{
    if let Some(name) = value.as_str()
    {
        return Some(name.to_string());
    }
    let object = value.as_object()?;
    let key = object.keys().next()?;
    return Some(key.clone());
}

pub(super) fn is_trace_stamp_valid(
    value: &serde_json::Value,
    label: &str,
    latest: &mut Option<u128>,
    notes: &mut Vec<String>,
) -> bool
{
    let Some(stamp) = duration_nanos(value) else
    {
        notes.push(format!("{label} has a missing or malformed `at` stamp"));
        return false;
    };
    if let Some(previous) = *latest
        && stamp < previous
    {
        notes.push(format!(
            "{label} stamp goes backwards; a replayable trace must be chronological within a stream"
        ));
        return false;
    }
    *latest = Some(stamp);
    return true;
}

pub(crate) fn trace_value_from_bytes(
    text: &[u8],
    notes: &mut Vec<String>,
) -> Option<serde_json::Value>
{
    let text = text.strip_prefix(&UTF8_BOM).unwrap_or(text);
    let trimmed = text
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .collect::<Vec<_>>();
    return if trimmed.first() == Some(&b'{')
    {
        serde_json::from_slice(text)
            .map_err(|err| {
                notes.push(format!("trace JSON does not parse: {err}"));
            })
            .ok()
    }
    else
    {
        let text = match std::str::from_utf8(text)
        {
            Ok(text) => text,
            Err(err) =>
            {
                notes.push(format!("trace TOML is not UTF-8: {err}"));
                return None;
            }
        };
        let value: toml::Value = match toml::from_str(text)
        {
            Ok(value) => value,
            Err(err) =>
            {
                notes.push(format!("trace TOML does not parse: {err}"));
                return None;
            }
        };
        serde_json::to_value(value)
            .map_err(|err| {
                notes.push(format!("trace TOML cannot be inspected: {err}"));
            })
            .ok()
    };
}

pub(crate) fn validate_trace_value(
    value: &serde_json::Value,
    notes: &mut Vec<String>,
) -> Option<InputTraceSummary>
{
    let object = value.as_object()?;
    let profile = object.get("profile").and_then(profile_label)?;
    let arrivals = object.get("arrivals")?.as_array()?;
    let mut arrival_latest = None;
    let mut stick_latest = None;
    let mut trigger_latest = None;
    let mut pointer_latest = None;
    let mut click_latest = None;
    for (index, arrival) in arrivals.iter().enumerate()
    {
        let Some(arrival) = arrival.as_object() else
        {
            notes.push(format!("arrival {index} is not a table"));
            return None;
        };
        if !arrival.contains_key("token")
        {
            notes.push(format!("arrival {index} has no token"));
            return None;
        }
        if !arrival.get("at").is_some_and(|stamp| {
            is_trace_stamp_valid(
                stamp,
                &format!("arrival {index}"),
                &mut arrival_latest,
                notes,
            )
        })
        {
            return None;
        }
    }

    let samples = |name: &str| {
        return object
            .get(name)
            .and_then(serde_json::Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
    };
    for (index, sample) in samples("sticks").iter().enumerate()
    {
        let Some(sample) = sample.as_object() else
        {
            notes.push(format!("stick sample {index} is not a table"));
            return None;
        };
        let side_ok = sample.get("side").is_some_and(|side| {
            side.as_str().is_some() || side.as_object().is_some_and(|object| object.len() == 1)
        });
        let axis = |name: &str| {
            sample
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value))
        };
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if !side_ok || axis("horizontal").is_none() || axis("vertical").is_none()
        {
            notes.push(format!(
                "stick sample {index} has an invalid side or an axis outside -1..=1"
            ));
            return None;
        }
        if !sample
            .get("at")
            .is_some_and(|stamp| {
                is_trace_stamp_valid(
                    stamp,
                    &format!("stick sample {index}"),
                    &mut stick_latest,
                    notes,
                )
            })
        {
            return None;
        }
    }
    for (index, sample) in samples("triggers").iter().enumerate()
    {
        let Some(sample) = sample.as_object() else
        {
            notes.push(format!("trigger sample {index} is not a table"));
            return None;
        };
        let trigger_ok = sample.get("trigger").is_some_and(|trigger| {
            trigger.as_str().is_some()
                || trigger
                    .as_object()
                    .is_some_and(|object| object.len() == 1)
        });
        let depth_ok = sample
            .get("depth")
            .and_then(serde_json::Value::as_f64)
            .is_some_and(|depth| depth.is_finite() && (0.0..=1.0).contains(&depth));
        if !trigger_ok || !depth_ok
        {
            notes.push(format!(
                "trigger sample {index} has an invalid trigger or a depth outside 0..=1"
            ));
            return None;
        }
        if !sample
            .get("at")
            .is_some_and(|stamp| {
                is_trace_stamp_valid(
                    stamp,
                    &format!("trigger sample {index}"),
                    &mut trigger_latest,
                    notes,
                )
            })
        {
            return None;
        }
    }
    for (index, sample) in samples("pointers").iter().enumerate()
    {
        let Some(sample) = sample.as_object() else
        {
            notes.push(format!("pointer sample {index} is not a table"));
            return None;
        };
        let finite = |name: &str| {
            sample
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .is_some_and(f64::is_finite)
        };
        if !finite("x") || !finite("y")
        {
            notes.push(format!("pointer sample {index} has a non-finite position"));
            return None;
        }
        if !sample
            .get("at")
            .is_some_and(|stamp| {
                is_trace_stamp_valid(
                    stamp,
                    &format!("pointer sample {index}"),
                    &mut pointer_latest,
                    notes,
                )
            })
        {
            return None;
        }
    }
    for (index, click) in samples("clicks").iter().enumerate()
    {
        let payload = click
            .as_object()
            .and_then(|object| object.values().next())
            .and_then(serde_json::Value::as_object)
            .or_else(|| click.as_object());
        let Some(payload) = payload else
        {
            notes.push(format!("click {index} is not a table or a tagged variant"));
            return None;
        };
        if !payload
            .get("at")
            .is_some_and(|stamp| {
                is_trace_stamp_valid(
                    stamp,
                    &format!("click {index}"),
                    &mut click_latest,
                    notes,
                )
            })
        {
            return None;
        }
    }
    let latest_nanos = [
        arrival_latest,
        stick_latest,
        trigger_latest,
        pointer_latest,
        click_latest,
    ]
    .into_iter()
    .flatten()
    .max();
    let duration_millis = latest_nanos
        .and_then(|nanos| nanos.checked_div(u128::from(NANOS_PER_MILLI)))
        .map(|millis| millis as u64);
    return Some(InputTraceSummary {
        profile,
        arrivals: arrivals.len(),
        sticks: samples("sticks").len(),
        triggers: samples("triggers").len(),
        pointers: samples("pointers").len(),
        clicks: samples("clicks").len(),
        duration_millis,
    });
}

pub(super) struct ParsedTrace
{
    pub(super) summary: Option<InputTraceSummary>,
    pub(super) looks_like_input_trace: bool,
}

pub(super) fn parse_trace(
    text: &[u8],
    notes: &mut Vec<String>,
) -> ParsedTrace
{
    let Some(value) = trace_value_from_bytes(text, notes)
    else
    {
        return ParsedTrace { summary: None, looks_like_input_trace: false };
    };
    let looks_like_input_trace = value.as_object().is_some_and(|object| {
        object.contains_key("profile") && object.contains_key("arrivals")
    });
    let summary = validate_trace_value(&value, notes);
    return ParsedTrace { summary, looks_like_input_trace };
}
