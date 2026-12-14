//! Format-aware inspection of linked experiment artifacts.
//!
//! A linked artifact is evidence only if its bytes are what its provider and
//! format claim. This module validates the two formats the manager currently
//! understands:
//!
//! - an Input Lab / XVPE capture trace, in the canonical XVPE
//!   `xvpe-trainer-capture::InputTrace` shape (`profile`, `arrivals`, optional
//!   `sticks`, `triggers`, `pointers`, `clicks`) as TOML or JSON. The canonical
//!   crate is an application crate in the XVPE workspace and is not published,
//!   so the manager validates the documented wire shape rather than linking it;
//! - an emulator save state, identified by its declared format or extension,
//!   with structural bounds. The manager never claims to parse a third-party
//!   machine-state layout it has no contract for.
//!
//! Anything else is an opaque artifact: hashed and allowed, with a note that no
//! format validation was performed. A declared format that fails validation is
//! refused, so an artifact cannot quietly claim to be a trace it is not.
use crate::prelude::*;

/// Nanosecond scales used by recorded-input timestamps.
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const NANOS_PER_MILLI: u64 = 1_000_000;
/// File signatures the inspector recognizes.
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const MAGIC_BYTES: usize = 4;
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
/// Bounds on an inspected artifact and its marker probe.
const MAX_ARTIFACT_BYTES: usize = 100_000;
const MARKER_BYTES: u64 = 256;
use super::content_identity::sha256_bytes;
use std::io::Read;

/// A trace larger than this is refused before parsing; the bound is a resource
/// guard, not a claim about how long a legitimate session may be.
const MAX_TRACE_BYTES: u64 = 64 * 1024 * 1024;
/// An emulator state larger than this is reported, not parsed.
const MAX_EMULATOR_STATE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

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

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EmulatorMemoryEntry
{
    pub(crate) name: String,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EmulatorStateSummary
{
    pub(crate) bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) container: Option<String>,
    /// The emulator core the state belongs to, when the format identifies one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) core: Option<String>,
    /// Number of entries in the state container, when it is a container.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) entries: Option<usize>,
    /// The version marker entry the core writes, when one was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version_marker: Option<String>,
    /// The marker's recorded value, when readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) state_version: Option<String>,
    /// Manager-derived hash of the sorted entry names and sizes. This identifies
    /// the layout for comparison; it is not a core-declared state-format hash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) layout_sha256: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) memory_entries: Vec<EmulatorMemoryEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub(crate) struct EmulatorContext
{
    pub(crate) version: u32,
    pub(crate) core_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) core_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_sha256: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) modifications: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) config_sha256: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) persistent_saves: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) determinism: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) host_extensions: Vec<String>,
}

fn read_emulator_context(
    path: &Path,
    notes: &mut Vec<String>,
) -> Result<Option<EmulatorContext>, ()>
{
    let context_path = emulator_context_path(path);
    let Ok(text) = read_capped(&context_path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(None);
    };
    let context: EmulatorContext = serde_json::from_str(&text).map_err(|err| {
        notes.push(format!(
            "emulator context {} is invalid: {err}",
            context_path.display()
        ));
    })?;
    if context.version != 1
    {
        notes.push(format!(
            "emulator context version {} is not supported",
            context.version
        ));
        return Err(());
    }
    if context.core_id.trim().is_empty()
    {
        notes.push("emulator context has no core id".to_string());
        return Err(());
    }
    notes.push(format!(
        "emulator context: core {}{}, system {}{}",
        context.core_id,
        context
            .core_version
            .as_deref()
            .map(|version| format!(" {version}"))
            .unwrap_or_default(),
        context.system.as_deref().unwrap_or("unknown"),
        context
            .determinism
            .as_deref()
            .map(|determinism| format!(", determinism {determinism}"))
            .unwrap_or_default()
    ));
    return Ok(Some(context));
}

fn emulator_context_path(path: &Path) -> PathBuf
{
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("state");
    return path.with_file_name(format!("{name}.context.json"));
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ArtifactInspection
{
    pub(crate) path: String,
    pub(crate) provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// `input-trace`, `emulator-state`, `opaque` or `directory`.
    pub(crate) kind: String,
    pub(crate) valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trace: Option<InputTraceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) emulator: Option<EmulatorStateSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) emulator_context: Option<EmulatorContext>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

fn normalized_value(value: Option<&str>) -> Option<String>
{
    return value
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
}

fn is_trace_format(format: Option<&str>) -> bool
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
        return Some(u128::from(secs) * u128::from(NANOS_PER_SECOND) + u128::from(nanos));
    }
    // A bare integer is accepted as nanoseconds; XVPE's own serializer writes
    // the `{secs, nanos}` table, and the note below records the leniency.
    if let Some(nanos) = value.as_u64()
    {
        return Some(u128::from(nanos));
    }
    return None;
}

fn profile_label(value: &serde_json::Value) -> Option<String>
{
    if let Some(name) = value.as_str()
    {
        return Some(name.to_string());
    }
    let object = value.as_object()?;
    let key = object.keys().next()?;
    return Some(key.clone());
}

fn is_trace_stamp_valid(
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

const MARKER: &str = "PCSX2 Savestate Version.id";
fn inspect_pcsx2_state(
    path: &Path,
    notes: &mut Vec<String>,
) -> Result<Pcsx2State, ()>
{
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

/// Validate an artifact without modifying or copying it.
pub(crate) fn inspect_artifact(
    provider: &str,
    declared_format: Option<&str>,
    path: &Path,
) -> Result<ArtifactInspection, AppError>
{
    let provider = provider.trim().to_ascii_lowercase();
    let declared = normalized_value(declared_format);
    let mut notes = Vec::new();
    let mut format = declared.clone();
    let mut kind = "opaque".to_string();
    let mut valid = true;
    let mut trace = None;
    let mut emulator = None;
    let mut emulator_context = None;

    if path.is_dir()
    {
        kind = "directory".to_string();
        notes.push("directory artifact: hashed as a tree, not format-validated".to_string());
    }
    else if provider == "emulator"
    {
        kind = "emulator-state".to_string();
        let inspection = inspect_emulator(path, declared.as_deref(), &mut notes);
        format = inspection.format;
        valid &= inspection.valid;
        emulator = inspection.summary;
        match read_emulator_context(path, &mut notes)
        {
            Ok(Some(context)) => emulator_context = Some(context),
            Ok(None) =>
            {
                notes.push(
                    "no emulator context sidecar; core version, guest image, configuration and determinism are unknown"
                        .to_string(),
                );
            }
            Err(()) =>
            {
                valid = false;
            }
        }
    }
    else if provider == "input-lab" || provider == "xvpe"
    {
        let extension_trace = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("toml")
                    || extension.eq_ignore_ascii_case("json")
            });
        let must_be_trace = is_trace_format(declared.as_deref());
        let inspect_as_trace = must_be_trace || (declared.is_none() && extension_trace);
        let metadata = fs::metadata(path)?;
        if metadata.len() > MAX_TRACE_BYTES
        {
            if must_be_trace
            {
                notes.push(format!(
                    "input trace is {} bytes, above the {MAX_TRACE_BYTES}-byte bound",
                    metadata.len()
                ));
                valid = false;
            }
            else
            {
                notes.push(format!(
                    "artifact is {} bytes, too large to inspect as an input trace",
                    metadata.len()
                ));
            }
        }
        else if inspect_as_trace
        {
            let bytes = fs::read(path)
                .with_context(|| format!("read input trace {}", path.display()))?;
            let mut trace_notes = Vec::new();
            let parsed = parse_trace(&bytes, &mut trace_notes);
            let summary = parsed.summary;
            let looks_like = parsed.looks_like_input_trace;
            if summary.is_some()
            {
                kind = "input-trace".to_string();
                format = Some(
                    declared
                        .clone()
                        .unwrap_or_else(|| "xvpe-input-trace".to_string()),
                );
                trace = summary;
                notes.extend(trace_notes);
            }
            else if must_be_trace || looks_like
            {
                valid = false;
                notes.extend(trace_notes);
                notes.push(format!(
                    "declared {} trace does not match the canonical InputTrace contract",
                    declared.as_deref().unwrap_or("input")
                ));
            }
            else
            {
                notes.extend(trace_notes);
                notes.push(
                    "artifact is not structured as an InputTrace; treating it as an opaque recording"
                        .to_string(),
                );
            }
        }
        else
        {
            notes.push(format!(
                "artifact is linked as provider `{provider}` with format `{}`; no format validation was applied",
                declared.as_deref().unwrap_or("unspecified")
            ));
        }
    }
    else
    {
        notes.push(format!(
            "no format validator for provider `{provider}`; the artifact is hashed and stored as evidence only"
        ));
    }
    return Ok(ArtifactInspection {
        path: path.display().to_string(),
        provider,
        format,
        kind,
        valid,
        trace,
        emulator,
        emulator_context,
        notes,
    });
}

fn inspect_emulator(
    path: &Path,
    declared: Option<&str>,
    notes: &mut Vec<String>,
) -> EmulatorInspection
{
    let metadata = match fs::metadata(path)
    {
        Ok(metadata) => metadata,
        Err(err) =>
        {
            notes.push(format!("cannot read emulator state metadata: {err}"));
            return EmulatorInspection { format: None, valid: false, summary: None };
        }
    };
    if !metadata.is_file()
    {
        notes.push("emulator state is not a regular file".to_string());
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    let bytes = metadata.len();
    if bytes == 0
    {
        notes.push("emulator state is empty".to_string());
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    if bytes > MAX_EMULATOR_STATE_BYTES
    {
        notes.push(format!(
            "emulator state is {bytes} bytes, above the {MAX_EMULATOR_STATE_BYTES}-byte inspection bound"
        ));
        return EmulatorInspection { format: None, valid: false, summary: None };
    }
    let inferred = emulator_format_from_extension(path);
    let format = declared
        .map(str::to_string)
        .or_else(|| inferred.clone());
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if declared.is_some() && inferred.is_some() && declared != inferred.as_deref()
    {
        notes.push(format!(
            "declared format `{}` does not match the `{}` extension; storing the declared format",
            declared.unwrap_or_default(),
            inferred.as_deref().unwrap_or_default()
        ));
    }
    let container = container_name(path);
    let mut core = None;
    let mut entries = None;
    let mut version_marker = None;
    let mut state_version = None;
    let mut layout_sha256 = None;
    let mut memory_entries = Vec::new();
    let mut valid = true;
    let pcsx2_shape = format.as_deref() == Some("pcsx2-p2s")
        || inferred.as_deref() == Some("pcsx2-p2s");
    if pcsx2_shape
    {
        match inspect_pcsx2_state(path, notes)
        {
            Ok(state) => apply_pcsx2_summary(
                state,
                Pcsx2Slots {
                    core: &mut core,
                    entries: &mut entries,
                    version_marker: &mut version_marker,
                    state_version: &mut state_version,
                    layout_sha256: &mut layout_sha256,
                    memory_entries: &mut memory_entries,
                },
            ),
            Err(()) =>
            {
                valid = false;
            }
        }
    }
    notes.push(
        "emulator state is opaque machine state; the manager records its identity and format but does not interpret or restore it"
            .to_string(),
    );
    return EmulatorInspection {
        format,
        valid,
        summary: Some(EmulatorStateSummary {
            bytes,
            container,
            core,
            entries,
            version_marker,
            state_version,
            layout_sha256,
            memory_entries,
        }),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the artifact under judgment is what these name.
    const SAMPLE_ARRIVALS: usize = 2;
    const SAMPLE_DURATION_MILLIS: u64 = 1000;
    const SAMPLE_ENTRY_BYTES: u64 = 16;
    const SAMPLE_MEMORY_BYTES: u64 = 128;

    #[test]
    fn validates_a_canonical_trace_and_rejects_a_broken_one()
    {
        let root = test_fixture("trace");
        let path = root.join("run.toml");
        fs::write(&path, TRACE_TOML).fixture("trace");
        let report = inspect_artifact("input-lab", None, &path).fixture("inspect");
        assert!(report.valid, "{:?}", report.notes);
        assert_eq!(report.kind, "input-trace", "{:?}", report.notes);
        let trace = report.trace.fixture("summary");
        assert_eq!(trace.profile, "Gamepad");
        assert_eq!(trace.arrivals, SAMPLE_ARRIVALS);
        assert_eq!(trace.sticks, 1);
        assert_eq!(trace.duration_millis, Some(SAMPLE_DURATION_MILLIS));

        let backwards = TRACE_TOML.replace("\"1000000000\"", "\"50000000\"");
        fs::write(&path, backwards).fixture("backwards");
        let report = inspect_artifact("input-lab", Some("xvpe-input-trace"), &path)
            .fixture("inspect");
        assert!(!report.valid);
        assert!(report.notes.iter().any(|note| note.contains("backwards")));

        let out_of_range = TRACE_TOML.replace("horizontal = 0.5", "horizontal = 4.0");
        fs::write(&path, out_of_range).fixture("out of range");
        let report = inspect_artifact("input-lab", None, &path).fixture("inspect");
        assert!(!report.valid);
        assert!(report.notes.iter().any(|note| note.contains("outside -1..=1")));

        let opaque = root.join("legacy.json");
        fs::write(&opaque, br#"{"events":[]}"#).fixture("legacy");
        let report = inspect_artifact("input-lab", None, &opaque).fixture("inspect");
        assert!(report.valid, "an existing opaque recording is still evidence");
        assert_eq!(report.kind, "opaque");
        assert!(report.notes.iter().any(|note| note.contains("opaque")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    const TRACE_TOML: &str = r#"
profile = "Gamepad"

[[arrivals]]
at = "100000000"

[arrivals.token]
Jump = {}
phase = "pressed"
origin = "observed"

[[arrivals]]
at = "1000000000"

[arrivals.token]
Fire = {}

[[sticks]]
side = "Left"
horizontal = 0.5
vertical = 0.0
at = "500000000"
"#;

    #[test]
    fn validates_emulator_state_identity_without_interpreting_it()
    {
        use std::io::Write;
        let root = test_fixture("state");
        let path = root.join("game.p2s");
        let file = fs::File::create(&path).fixture("state file");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("PCSX2 Savestate Version.id", options)
            .fixture("version entry");
        writer.write_all(b"2.0").fixture("version");
        writer
            .start_file("eeMemory.bin", options)
            .fixture("memory entry");
        writer.write_all(&[0u8; SAMPLE_ENTRY_BYTES as usize]).fixture("memory");
        writer.finish().fixture("finish zip");
        let report = inspect_artifact("emulator", None, &path).fixture("inspect");
        assert!(report.valid, "{:?}", report.notes);
        assert_eq!(report.kind, "emulator-state");
        assert_eq!(report.format.as_deref(), Some("pcsx2-p2s"));
        let state = report.emulator.fixture("state");
        assert!(state.bytes > 0);
        assert_eq!(state.container.as_deref(), Some("zip"));
        assert_eq!(state.core.as_deref(), Some("pcsx2"));
        assert_eq!(state.entries, Some(SAMPLE_ARRIVALS));
        assert_eq!(
            state.version_marker.as_deref(),
            Some("PCSX2 Savestate Version.id")
        );
        assert_eq!(state.state_version.as_deref(), Some("2.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(
            state
                .layout_sha256
                .as_deref()
                .is_some_and(|hash| hash.starts_with("sha256:"))
        );
        assert!(
            state
                .memory_entries
                .iter()
                .any(|entry| entry.name == "eeMemory.bin" && entry.bytes == SAMPLE_ENTRY_BYTES)
        );
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.contains("validated PCSX2"))
        );
        fs::write(
            root.join("game.p2s.context.json"),
            r#"{"version":1,"core_id":"pcsx2","core_version":"2.0","system":"ps2","image_sha256":"sha256:image","config_sha256":"sha256:config","determinism":"strict"}"#,
        )
        .fixture("context");
        let report = inspect_artifact("emulator", None, &path).fixture("inspect");
        assert!(report.valid);
        let context = report.emulator_context.fixture("context");
        assert_eq!(context.core_id, "pcsx2");
        assert_eq!(context.image_sha256.as_deref(), Some("sha256:image"));
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.contains("emulator context"))
        );
        fs::write(
            root.join("game.p2s.context.json"),
            r#"{"version":9,"core_id":"pcsx2"}"#,
        )
        .fixture("bad context");
        let report = inspect_artifact("emulator", None, &path).fixture("inspect");
        assert!(!report.valid);

        // A renamed file is not a PCSX2 state: the marker inside the ZIP is what
        // identifies the format.
        let fake = root.join("fake.p2s");
        fs::write(&fake, vec![0u8; SAMPLE_MEMORY_BYTES as usize]).fixture("fake state");
        let report = inspect_artifact("emulator", None, &fake).fixture("inspect");
        assert!(!report.valid);
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.contains("does not open as one"))
        );
        // A caller-declared name cannot bypass the identity the extension
        // carries: a .p2s is still required to be a PCSX2 container.
        let report = inspect_artifact("emulator", Some("custom-state"), &fake)
            .fixture("inspect");
        assert!(!report.valid, "{:?}", report.notes);

        let empty = root.join("empty.sav");
        fs::write(&empty, b"").fixture("empty");
        let report = inspect_artifact("emulator", Some("generic-savestate"), &empty)
            .fixture("inspect");
        assert!(!report.valid);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_fixture(name: &str) -> PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-artifact-inspect-{}-{}-{name}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        return root;
    }
}
