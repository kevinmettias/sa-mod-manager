//! Validation of a PCSX2 `.p2s` ZIP save state: version marker, memory entries and layout identity.

use super::super::content_identity::sha256_bytes;
use std::io::Read;
use super::{EmulatorMemoryEntry, Path, fs};

/// Bounds on an inspected artifact and its marker probe.
pub(super) const MAX_ARTIFACT_BYTES: usize = 100_000;

pub(super) const MARKER_BYTES: u64 = 256;

/// The summary slots a parsed PCSX2 state fills.
pub(super) struct Pcsx2Slots<'a>
{
    pub(super) core: &'a mut Option<String>,
    pub(super) entries: &'a mut Option<usize>,
    pub(super) version_marker: &'a mut Option<String>,
    pub(super) state_version: &'a mut Option<String>,
    pub(super) layout_sha256: &'a mut Option<String>,
    pub(super) memory_entries: &'a mut Vec<EmulatorMemoryEntry>,
}

pub(super) fn apply_pcsx2_summary(state: Pcsx2State, slots: Pcsx2Slots<'_>)
{
    *slots.core = Some("pcsx2".to_string());
    *slots.entries = Some(state.entries);
    *slots.version_marker = Some(state.marker);
    *slots.state_version = state.version;
    *slots.layout_sha256 = Some(state.layout_sha256);
    *slots.memory_entries = state.memory_entries;
}

#[derive(Clone, Debug)]
pub(super) struct Pcsx2State
{
    pub(super) entries: usize,
    pub(super) marker: String,
    pub(super) version: Option<String>,
    pub(super) layout_sha256: String,
    pub(super) memory_entries: Vec<EmulatorMemoryEntry>,
}

pub(super) const MARKER: &str = "PCSX2 Savestate Version.id";

pub(super) fn inspect_pcsx2_state(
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

pub(super) fn is_emulator_memory_entry(name: &str) -> bool
{
    return name == "eeMemory.bin"
        || name == "iopMemory.bin"
        || name == "Scratchpad.bin"
        || name.starts_with("vu") && name.contains("Memory")
        || name.contains("Memory.bin");
}
