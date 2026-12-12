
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
    let duration_millis = latest_nanos.map(|nanos| (nanos / u128::from(NANOS_PER_MILLI)) as u64);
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

struct ParsedTrace
{
    summary: Option<InputTraceSummary>,
    looks_like_input_trace: bool,
}

fn parse_trace(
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

fn emulator_format_from_extension(path: &Path) -> Option<String>
{
    let extension = path
        .extension()
        .and_then(OsStr::to_str)?
        .to_ascii_lowercase();
    return match extension.as_str()
    {
        "p2s" => Some("pcsx2-p2s".to_string()),
        "sav" | "state" => Some("generic-savestate".to_string()),
        "ppst" => Some("ppsspp-ppst".to_string()),
        "dmp" => Some("generic-dump".to_string()),
        _ => None,
    };
}

fn container_name(path: &Path) -> Option<String>
{
    let mut header = [0u8; MAGIC_BYTES];
    let mut file = fs::File::open(path).ok()?;
    use std::io::Read;
    let read = file.read(&mut header).ok()?;
    let header = &header[..read];
    if header.starts_with(&GZIP_MAGIC)
    {
        return Some("gzip".to_string());
    }
    if header.starts_with(b"PK\x03\x04")
    {
        return Some("zip".to_string());
    }
    if header.starts_with(&ZSTD_MAGIC)
    {
        return Some("zstd".to_string());
    }
    return None;
}

/// The summary slots a parsed PCSX2 state fills.
struct Pcsx2Slots<'a>
{
    core: &'a mut Option<String>,
    entries: &'a mut Option<usize>,
    version_marker: &'a mut Option<String>,
    state_version: &'a mut Option<String>,
    layout_sha256: &'a mut Option<String>,
    memory_entries: &'a mut Vec<EmulatorMemoryEntry>,
}

fn apply_pcsx2_summary(state: Pcsx2State, slots: Pcsx2Slots<'_>)
{
    *slots.core = Some("pcsx2".to_string());
    *slots.entries = Some(state.entries);
    *slots.version_marker = Some(state.marker);
    *slots.state_version = state.version;
    *slots.layout_sha256 = Some(state.layout_sha256);
    *slots.memory_entries = state.memory_entries;
}

#[derive(Clone, Debug)]
struct Pcsx2State
{
    entries: usize,
    marker: String,
    version: Option<String>,
    layout_sha256: String,
    memory_entries: Vec<EmulatorMemoryEntry>,
}

fn inspect_pcsx2_state(
    path: &Path,
    notes: &mut Vec<String>,
) -> Result<Pcsx2State, ()>
{
    const MARKER: &str = "PCSX2 Savestate Version.id";
    let file = fs::File::open(path).map_err(|err| {
        notes.push(format!("cannot open PCSX2 state: {err}"));
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| {
        notes.push(format!(
            "PCSX2 `.p2s` is a ZIP container, but this file does not open as one: {err}"
        ));
    })?;
    if archive.len() > MAX_ARTIFACT_BYTES
    {
        notes.push(format!(
            "PCSX2 state declares {} ZIP entries, above the inspection bound",
            archive.len()
        ));
        return Err(());
    }
    let mut version = None;
    {
        let marker_file = archive.by_name(MARKER).map_err(|err| {
            notes.push(format!(
                "ZIP container has no `{MARKER}` entry, so it is not a PCSX2 save state: {err}"
            ));
        })?;
        let mut marker_text = String::new();
        let _ = marker_file.take(MARKER_BYTES).read_to_string(&mut marker_text);
        if !marker_text.trim().is_empty()
        {
            version = Some(marker_text.trim().to_string());
        }
    }
    let mut layout = Vec::with_capacity(archive.len());
    let mut memory_entries = Vec::new();
    for index in 0..archive.len()
    {
        let entry = archive.by_index(index).map_err(|err| {
            notes.push(format!("cannot inspect PCSX2 ZIP entry {index}: {err}"));
        })?;
        let name = entry.name().to_string();
        let bytes = entry.size();
        if is_emulator_memory_entry(&name)
        {
            memory_entries.push(EmulatorMemoryEntry {
                name: name.clone(),
                bytes,
            });
        }
        layout.push((name, bytes));
    }
    if memory_entries.is_empty()
    {
        notes.push(
            "PCSX2 state has the version marker but no recognized memory entry"
                .to_string(),
        );
    }
    else
    {
        notes.push(format!(
            "PCSX2 memory entries: {}",
            memory_entries
                .iter()
                .map(|entry| format!("{} ({} bytes)", entry.name, entry.bytes))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    layout.sort();
    let layout_json = serde_json::to_string(
        &layout
            .iter()
            .map(|(name, bytes)| serde_json::json!([name, bytes]))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_default();
    let layout_sha256 = sha256_bytes(layout_json.as_bytes());
    notes.push(format!(
        "validated PCSX2 ZIP state: {len} entry/entries and version marker `{MARKER}`",
        len = layout.len()
    ));
    return Ok(Pcsx2State {
        entries: layout.len(),
        marker: MARKER.to_string(),
        version,
        layout_sha256,
        memory_entries,
    });
}

fn is_emulator_memory_entry(name: &str) -> bool
{
    return name == "eeMemory.bin"
        || name == "iopMemory.bin"
        || name == "Scratchpad.bin"
        || name.starts_with("vu") && name.contains("Memory")
        || name.contains("Memory.bin");
}

struct EmulatorInspection
{
    format: Option<String>,
    valid: bool,
    summary: Option<EmulatorStateSummary>,
}
