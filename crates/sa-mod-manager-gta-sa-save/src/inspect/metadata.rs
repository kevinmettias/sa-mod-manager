//! Read-only inspection of a save file into reported fields and the metadata a save revision carries.

use super::{Serialize, Deserialize, Path, AppError, ErrorContext, fs, SA_SAVE_MAX_BYTES, SA_SAVE_BYTES, SA_CHECKSUM_OFFSET, u32_at, block_payload_offsets, U32_BYTES, SA_NAME_BYTES, ON_MISSION_ADDRESS_OFFSET, STATS_BLOCK_INDEX, BLOCK_15_INDEX, BLOCK_15_SIZE, additive_checksum};

/// The semantic fields worth carrying on a save revision.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<String>,
    pub checksum_ok: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SaSaveInfo
{
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    pub bytes: usize,
    pub checksum_ok: bool,
    pub block_markers: usize,
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_mission_address: Option<u32>,
    /// Why the parsed values can be trusted (or not).
    pub confidence: Vec<String>,
}

pub fn inspect_save_file(path: &Path) -> Result<SaSaveInfo, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    let file = path.display().to_string();
    let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    return inspect_save_file_bytes(&bytes, &file, file_name);
}

/// Inspect a GTA SA save from its file bytes.
pub fn inspect_save_file_bytes(
    bytes: &[u8],
    file: &str,
    file_name: &str,
) -> Result<SaSaveInfo, AppError>
{
    if bytes.len() > SA_SAVE_MAX_BYTES
    {
        return Err(AppError::Usage(format!(
            "{file} is {} bytes, too large for a GTA SA save",
            bytes.len()
        )));
    }
    let mut confidence = Vec::new();
    let expected_size = bytes.len() == SA_SAVE_BYTES;
    confidence.push(if expected_size
    {
        "file size matches the 0x31800-byte SA save".to_string()
    }
    else
    {
        format!(
            "file size is {} bytes, not the expected {SA_SAVE_BYTES}; values may be wrong",
            bytes.len()
        )
    });
    let checksum_ok = if bytes.len() == SA_SAVE_BYTES
    {
        let sum = additive_checksum(&bytes);
        let stored = u32_at(&bytes, SA_CHECKSUM_OFFSET).unwrap_or(u32::MAX);
        sum == stored
    }
    else
    {
        false
    };
    confidence.push(if checksum_ok
    {
        "additive checksum matches".to_string()
    }
    else
    {
        "additive checksum does not match (edited or not an SA save)".to_string()
    });

    let payloads = block_payload_offsets(&bytes);
    confidence.push(format!("{} BLOCK marker(s) found", payloads.len()));
    let version = payloads
        .first()
        .and_then(|start| u32_at(&bytes, *start))
        .unwrap_or_default();
    let save_name = payloads.first().map(|start| save_name_at(&bytes, *start));

    // Block 1: skip the variable global-variable area to reach the script
    // section whose offsets the format documents.
    let mut on_mission_address = None;
    if let Some(block_1) = payloads.get(1)
    {
        if let Some(global_bytes) = u32_at(&bytes, *block_1)
        {
            let section = bytes
                .get(*block_1..)
                .and_then(|payload| payload.get(U32_BYTES..))
                .and_then(|globals| globals.get(global_bytes as usize..))
                .unwrap_or_default();
            on_mission_address = u32_at(section, ON_MISSION_ADDRESS_OFFSET);
        }
    }

    // Block 15 is the dedicated player-info block. Its first dword is 0x28.
    let block_15 = payloads.get(BLOCK_15_INDEX).copied().or_else(|| {
        payloads
            .iter()
            .copied()
            .find(|start| u32_at(&bytes, *start) == Some(BLOCK_15_SIZE))
    });
    let money = block_15.and_then(|start| {
        if u32_at(&bytes, start) != Some(BLOCK_15_SIZE)
        {
            confidence.push(
                "candidate block 15 does not start with the 0x28 size dword".to_string(),
            );
            return None;
        }
        confidence.push("block 15 internal size dword is 0x28".to_string());
        let value = u32_at(&bytes, start.checked_add(U32_BYTES)?)? as i32;
        return Some(i64::from(value));
    });

    return Ok(SaSaveInfo {
        file: file.to_string(),
        slot: slot_from_file_name(file_name),
        bytes: bytes.len(),
        checksum_ok,
        block_markers: payloads.len(),
        version,
        save_name,
        money,
        completed: payloads.get(STATS_BLOCK_INDEX).and_then(|start| return completed_at(&bytes, *start)),
        on_mission_address,
        confidence,
    });
}

/// The game's own percentage, as the statistics screen works it out: progress
/// made of the total, the first two statistics.
fn completed_at(bytes: &[u8], stats: usize) -> Option<String>
{
    let made = f32::from_bits(u32_at(bytes, stats)?);
    let total = f32::from_bits(u32_at(bytes, stats.checked_add(U32_BYTES)?)?);
    let percent = made / total * 100.0;
    return (percent.is_finite() && percent >= 0.0).then(|| return percent_text(percent.min(100.0)));
}

pub(super) fn percent_text(percent: f32) -> String
{
    return format!("{percent:.2}%");
}

/// The save name in block 0's payload, after its version dword and up to its
/// terminator; a truncated field reads as far as the file goes.
fn save_name_at(bytes: &[u8], block_0: usize) -> String
{
    let after_version = block_0
        .checked_add(U32_BYTES)
        .and_then(|name_start| bytes.get(name_start..))
        .unwrap_or_default();
    let raw = after_version.get(..SA_NAME_BYTES).unwrap_or(after_version);
    let name = raw.split(|byte| *byte == 0).next().unwrap_or(raw);
    return String::from_utf8_lossy(name).trim().to_string();
}

pub(super) fn slot_from_name(path: &Path) -> Option<u8>
{
    return slot_from_file_name(path.file_name()?.to_str()?);
}

fn slot_from_file_name(name: &str) -> Option<u8>
{
    let slot = name.strip_prefix("GTASAsf")?.strip_suffix(".b")?;
    return slot.parse::<u8>().ok();
}

/// Metadata for a save file that verifies; `None` for anything that is not a
/// checksum-valid SA save, so history never records guessed values.
pub fn inspect_save_metadata(path: &Path) -> Option<SaveMetadata>
{
    let bytes = fs::read(path).ok()?;
    let file = path.display().to_string();
    let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    return inspect_save_metadata_bytes(&bytes, &file, file_name);
}

/// Metadata from a save file's bytes when the save verifies.
pub fn inspect_save_metadata_bytes(
    bytes: &[u8],
    file: &str,
    file_name: &str,
) -> Option<SaveMetadata>
{
    let info = inspect_save_file_bytes(bytes, file, file_name).ok()?;
    if !info.checksum_ok
    {
        return None;
    }
    return Some(SaveMetadata {
        slot: info.slot,
        name: info.save_name,
        money: info.money,
        completed: info.completed,
        checksum_ok: info.checksum_ok,
    });
}
