//! Read-only inspection of GTA San Andreas save files.
//!
//! Format facts (file size 0x31800, `BLOCK`-framed payloads, block 0 header,
//! block 1 script fields, block 15 money, trailing additive checksum) follow the
//! GTAMods format description. Nothing here writes: edits require checksum
//! recalculation and are deliberately out of scope.

use crate::prelude::*;

const SA_SAVE_BYTES: usize = 0x31800;
const SA_CHECKSUM_OFFSET: usize = 0x317FC;
#[cfg(test)]
const BLOCK_0_BYTES: usize = 0x138;
const BLOCK_15_SIZE: u32 = 0x28;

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

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset + 4)?;
    return Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]));
}

fn block_payload_offsets(bytes: &[u8]) -> Vec<usize>
{
    let mut offsets = Vec::new();
    let mut index = 0usize;
    while index + 5 <= bytes.len()
    {
        if &bytes[index..index + 5] == b"BLOCK"
        {
            offsets.push(index + 5);
            index += 5;
        }
        else
        {
            index += 1;
        }
    }
    return offsets;
}

fn slot_from_name(path: &Path) -> Option<u8>
{
    let name = path.file_name()?.to_str()?;
    let slot = name.strip_prefix("GTASAsf")?.strip_suffix(".b")?;
    return slot.parse::<u8>().ok();
}

pub(crate) fn inspect_save_file(path: &Path) -> Result<SaSaveInfo, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    if bytes.len() > 4 * SA_SAVE_BYTES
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
        let sum = bytes[..SA_CHECKSUM_OFFSET]
            .iter()
            .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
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
    let save_name = payloads.first().map(|start| {
        let end = (*start + 4 + 100).min(bytes.len());
        let raw = &bytes[(*start + 4).min(end)..end];
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).trim().to_string()
    });

    // Block 1: skip the variable global-variable area to reach the script
    // section whose offsets the format documents.
    let mut mission_count = None;
    let mut on_mission_address = None;
    if let Some(block_1) = payloads.get(1)
    {
        if let Some(global_bytes) = u32_at(&bytes, *block_1)
        {
            let section = *block_1 + 4 + global_bytes as usize;
            mission_count = u32_at(&bytes, section + 0x08FA);
            on_mission_address = u32_at(&bytes, section + 0x0578);
        }
    }

    // Block 15 is the dedicated player-info block. Its first dword is 0x28.
    let block_15 = payloads.get(15).copied().or_else(|| {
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
        let value = u32_at(&bytes, start + 4)? as i32;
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

#[cfg(test)]
pub(crate) fn sample_save_bytes(money: i32, missions: u32) -> Vec<u8>
{
    let mut bytes = vec![0u8; SA_SAVE_BYTES];
    let write_block = |bytes: &mut Vec<u8>, offset: usize, payload: &[u8]| {
        bytes[offset..offset + 5].copy_from_slice(b"BLOCK");
        let start = offset + 5;
        bytes[start..start + payload.len()].copy_from_slice(payload);
        return start;
    };
    let mut header = vec![0u8; BLOCK_0_BYTES];
    header[..4].copy_from_slice(&1u32.to_le_bytes());
    header[4..8].copy_from_slice(b"TEST");
    write_block(&mut bytes, 0, &header);
    let block_1 = 5 + BLOCK_0_BYTES;
    let mut script = vec![0u8; 4 + 0x0900];
    script[..4].copy_from_slice(&0u32.to_le_bytes());
    script[4 + 0x0578..4 + 0x057C].copy_from_slice(&0u32.to_le_bytes());
    script[4 + 0x08FA..4 + 0x08FE].copy_from_slice(&missions.to_le_bytes());
    write_block(&mut bytes, block_1, &script);
    let mut offset = block_1 + 5 + script.len();
    for _ in 2..15
    {
        write_block(&mut bytes, offset, &[0u8; 8]);
        offset += 5 + 8;
    }
    let mut player = vec![0u8; 0x2C];
    player[..4].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
    player[4..8].copy_from_slice(&money.to_le_bytes());
    write_block(&mut bytes, offset, &player);
    let sum = bytes[..SA_CHECKSUM_OFFSET]
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
    bytes[SA_CHECKSUM_OFFSET..].copy_from_slice(&sum.to_le_bytes());
    return bytes;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sample_save(money: i32, missions: u32) -> Vec<u8>
    {
        let mut bytes = vec![0u8; SA_SAVE_BYTES];
        let mut write_block = |offset: usize, payload: &[u8]| {
            bytes[offset..offset + 5].copy_from_slice(b"BLOCK");
            let start = offset + 5;
            bytes[start..start + payload.len()].copy_from_slice(payload);
            return start;
        };
        // Block 0: version + name.
        let mut header = vec![0u8; BLOCK_0_BYTES];
        header[..4].copy_from_slice(&1u32.to_le_bytes());
        header[4..8].copy_from_slice(b"TEST");
        write_block(0, &header);
        // Block 1: no globals, then the script section fields.
        let block_1 = 5 + BLOCK_0_BYTES;
        let mut script = vec![0u8; 4 + 0x0900];
        script[..4].copy_from_slice(&0u32.to_le_bytes());
        script[4 + 0x0578..4 + 0x057C].copy_from_slice(&0u32.to_le_bytes());
        script[4 + 0x08FA..4 + 0x08FE].copy_from_slice(&missions.to_le_bytes());
        write_block(block_1, &script);
        // Blocks 2..14 get a minimal marker; block 15 carries money.
        let mut offset = block_1 + 5 + script.len();
        for _ in 2..15
        {
            write_block(offset, &[0u8; 8]);
            offset += 5 + 8;
        }
        let mut player = vec![0u8; 0x2C];
        player[..4].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
        player[4..8].copy_from_slice(&money.to_le_bytes());
        write_block(offset, &player);
        let sum = bytes[..SA_CHECKSUM_OFFSET]
            .iter()
            .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
        bytes[SA_CHECKSUM_OFFSET..].copy_from_slice(&sum.to_le_bytes());
        return bytes;
    }

    #[test]
    fn reads_money_missions_and_checksum()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-inspect-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("fixture");
        let path = root.join("GTASAsf2.b");
        fs::write(&path, sample_save(123_456, 41)).expect("write save");
        let info = inspect_save_file(&path).expect("inspect");
        assert!(info.checksum_ok);
        assert_eq!(info.slot, Some(2));
        assert_eq!(info.version, 1);
        assert_eq!(info.save_name.as_deref(), Some("TEST"));
        assert_eq!(info.money, Some(123_456));
        assert_eq!(info.mission_count, Some(41));
        assert!(info.block_markers >= 16);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
