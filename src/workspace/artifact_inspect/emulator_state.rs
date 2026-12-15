//! Structural inspection of an emulator save state: declared or inferred format, container signature and size bounds.

use super::{Serialize, Path, OsStr, fs, inspect_pcsx2_state, apply_pcsx2_summary, Pcsx2Slots};

pub(super) const MAGIC_BYTES: usize = 4;

pub(super) const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

pub(super) const ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

/// An emulator state larger than this is reported, not parsed.
pub(super) const MAX_EMULATOR_STATE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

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

pub(super) fn emulator_format_from_extension(path: &Path) -> Option<String>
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

pub(super) fn container_name(path: &Path) -> Option<String>
{
    let mut header = [0u8; MAGIC_BYTES];
    let mut file = fs::File::open(path).ok()?;
    use std::io::Read;
    let read = file.read(&mut header).ok()?;
    let header = header.get(..read)?;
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

pub(super) struct EmulatorInspection
{
    pub(super) format: Option<String>,
    pub(super) valid: bool,
    pub(super) summary: Option<EmulatorStateSummary>,
}

pub(super) fn inspect_emulator(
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
