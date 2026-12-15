//! Read-only inspection of a save file into reported fields and the metadata a save revision carries.

use super::{Serialize, Deserialize, Path, AppError, ErrorContext, fs, SA_SAVE_MAX_BYTES, SA_SAVE_BYTES, SA_CHECKSUM_OFFSET, u32_at, block_payload_offsets, U32_BYTES, SA_NAME_BYTES, MISSION_COUNT_OFFSET, ON_MISSION_ADDRESS_OFFSET, BLOCK_15_INDEX, BLOCK_15_SIZE, additive_checksum};

/// The semantic fields worth carrying on a save revision.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveMetadata
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) missions: Option<u32>,
    pub(crate) checksum_ok: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaSaveInfo
{
    pub(crate) file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) slot: Option<u8>,
    pub(crate) bytes: usize,
    pub(crate) checksum_ok: bool,
    pub(crate) block_markers: usize,
    pub(crate) version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) money: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mission_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) on_mission_address: Option<u32>,
    /// Why the parsed values can be trusted (or not).
    pub(crate) confidence: Vec<String>,
}

pub(crate) fn inspect_save_file(path: &Path) -> Result<SaSaveInfo, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    if bytes.len() > SA_SAVE_MAX_BYTES
    {
        return Err(AppError::Usage(format!(
            "{} is {} bytes, too large for a GTA SA save",
            path.display(),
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
    let mut mission_count = None;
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
            mission_count = u32_at(section, MISSION_COUNT_OFFSET);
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
        file: path.display().to_string(),
        slot: slot_from_name(path),
        bytes: bytes.len(),
        checksum_ok,
        block_markers: payloads.len(),
        version,
        save_name,
        money,
        mission_count,
        on_mission_address,
        confidence,
    });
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
    let name = path.file_name()?.to_str()?;
    let slot = name.strip_prefix("GTASAsf")?.strip_suffix(".b")?;
    return slot.parse::<u8>().ok();
}

/// Metadata for a save file that verifies; `None` for anything that is not a
/// checksum-valid SA save, so history never records guessed values.
pub(crate) fn inspect_save_metadata(path: &Path) -> Option<SaveMetadata>
{
    let info = inspect_save_file(path).ok()?;
    if !info.checksum_ok
    {
        return None;
    }
    return Some(SaveMetadata {
        slot: info.slot,
        name: info.save_name,
        money: info.money,
        missions: info.mission_count,
        checksum_ok: info.checksum_ok,
    });
}
