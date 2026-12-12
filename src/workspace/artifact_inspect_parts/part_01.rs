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
