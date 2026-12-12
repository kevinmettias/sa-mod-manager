use crate::prelude::*;

const SA_SAVE_BYTES: usize = 0x31800;
/// A file up to four times the canonical size is judged (and rejected) rather
/// than read as a different format.
const SA_SAVE_MAX_BYTES: usize = 4 * SA_SAVE_BYTES;
const SA_CHECKSUM_OFFSET: usize = 0x317FC;
const SA_NAME_BYTES: usize = 100;
const SA_MONEY_MAX: i64 = 999_999_999;
/// A little-endian `u32` field is four bytes.
const U32_BYTES: usize = 4;
/// Every payload is framed by the five-byte `BLOCK` marker.
const BLOCK_MARKER_BYTES: usize = 5;
const BLOCK_MARKER: &[u8; BLOCK_MARKER_BYTES] = b"BLOCK";
const BLOCK_0_BYTES: usize = 0x138;
const BLOCK_1_MARKER: usize = BLOCK_MARKER_BYTES + BLOCK_0_BYTES;
/// The player-info block (money) is block 15 in the documented framing.
const BLOCK_15_INDEX: usize = 15;
const BLOCK_15_SIZE: u32 = 0x28;
/// Block 15's payload opens with its size dword and then the money value.
const BLOCK_15_HEADER_BYTES: usize = 2 * U32_BYTES;
#[cfg(test)]
const BLOCK_15_PAYLOAD_BYTES: usize = 0x2C;
/// Blocks between the header block (0) and the player-info block (15).
#[cfg(test)]
const FIRST_EMPTY_BLOCK_INDEX: usize = 2;
/// Script section offsets the format documents for the two editable fields.
#[cfg(test)]
const SCRIPT_GLOBAL_AREA_BYTES: usize = 0x0900;
const ON_MISSION_ADDRESS_OFFSET: usize = 0x0578;
#[cfg(test)]
const ON_MISSION_ADDRESS_END: usize = ON_MISSION_ADDRESS_OFFSET + U32_BYTES;
const MISSION_COUNT_OFFSET: usize = 0x08FA;
#[cfg(test)]
const MISSION_COUNT_END: usize = MISSION_COUNT_OFFSET + U32_BYTES;
/// Blocks 2..14 carry an empty eight-byte payload in the canonical framing.
#[cfg(test)]
const EMPTY_BLOCK_PAYLOAD_BYTES: usize = 8;
/// Fixed marker count a canonical save carries (header, script, 13 empties,
/// player info).
#[cfg(test)]
const CANONICAL_BLOCK_COUNT: usize = 16;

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
    let slice = bytes.get(offset..offset + U32_BYTES)?;
    let array = <[u8; U32_BYTES]>::try_from(slice).ok()?;
    return Some(u32::from_le_bytes(array));
}

fn block_payload_offsets(bytes: &[u8]) -> Vec<usize>
{
    let mut offsets = Vec::new();
    let mut index = 0usize;
    while index + BLOCK_MARKER_BYTES <= bytes.len()
    {
        if &bytes[index..index + BLOCK_MARKER_BYTES] == BLOCK_MARKER
        {
            offsets.push(index + BLOCK_MARKER_BYTES);
            index += BLOCK_MARKER_BYTES;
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
        let end = (*start + U32_BYTES + SA_NAME_BYTES).min(bytes.len());
        let raw = &bytes[(*start + U32_BYTES).min(end)..end];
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
            let section = *block_1 + U32_BYTES + global_bytes as usize;
            mission_count = u32_at(&bytes, section + MISSION_COUNT_OFFSET);
            on_mission_address = u32_at(&bytes, section + ON_MISSION_ADDRESS_OFFSET);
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
        let value = u32_at(&bytes, start + U32_BYTES)? as i32;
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

/// Validate the framing around the two fields the editor may change. The
/// checksum proves integrity, not that a field offset was inferred from the
/// right block: block 0 has a fixed size, so block 1's marker can be checked at
/// its exact position, and the player-info block must be the unique candidate
/// whose payload starts with its size dword.
fn strict_edit_offsets(bytes: &[u8]) -> Result<(usize, usize), AppError>
{
    if bytes.len() != SA_SAVE_BYTES || &bytes[..BLOCK_MARKER_BYTES] != BLOCK_MARKER
    {
        return Err(AppError::Usage(
            "save does not begin with a BLOCK-framed header".to_string(),
        ));
    }
    if &bytes[BLOCK_1_MARKER..BLOCK_1_MARKER + BLOCK_MARKER_BYTES] != BLOCK_MARKER
    {
        return Err(AppError::Usage(format!(
            "block 1 marker is not at its fixed position {BLOCK_1_MARKER:#x}; refusing to infer offsets from marker scans"
        )));
    }
    let block_0_payload = BLOCK_MARKER_BYTES;
    let name_offset = block_0_payload + U32_BYTES;
    if name_offset + SA_NAME_BYTES > BLOCK_1_MARKER
    {
        return Err(AppError::Usage(
            "save name field crosses the fixed block-0 boundary".to_string(),
        ));
    }
    let payloads = block_payload_offsets(bytes);
    let mut candidates = payloads
        .iter()
        .copied()
        .filter(|start| {
            *start > BLOCK_1_MARKER
                && u32_at(bytes, *start) == Some(BLOCK_15_SIZE)
                && *start + BLOCK_15_HEADER_BYTES <= SA_CHECKSUM_OFFSET
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates.dedup();
    let preferred = payloads
        .get(BLOCK_15_INDEX)
        .copied()
        .filter(|start| candidates.contains(start));
    let money_block = match preferred
    {
        Some(start) => start,
        None =>
        {
            return match candidates.len()
            {
                0 => Err(AppError::Usage(
                    "save has no player-info block to edit".to_string(),
                )),
                1 => Ok((name_offset, candidates[0] + U32_BYTES)),
                count =>
                {
                    Err(AppError::Usage(format!(
                        "save has {count} possible player-info blocks; refusing an ambiguous edit"
                    )))
                }
            };
        }
    };
    return Ok((name_offset, money_block + U32_BYTES));
}

/// A checksum-valid GTA SA save opened for bounded semantic edits. The bytes
/// are held in memory; the source file is never written.
#[derive(Clone, Debug)]
pub(crate) struct SaSaveDocument
{
    source: PathBuf,
    original_sha256: String,
    original_name: String,
    original_money: i64,
    bytes: Vec<u8>,
    name_offset: usize,
    money_offset: usize,
}

/// What a derived save changed, and the hashes that identify both sides.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaSaveEditReport
{
    pub(crate) source: String,
    pub(crate) output: String,
    pub(crate) source_sha256: String,
    pub(crate) output_sha256: String,
    pub(crate) changes: Vec<String>,
}

fn additive_checksum(bytes: &[u8]) -> u32
{
    return bytes[..SA_CHECKSUM_OFFSET]
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
}

fn rewrite_checksum(bytes: &mut [u8])
{
    let sum = additive_checksum(bytes);
    bytes[SA_CHECKSUM_OFFSET..SA_CHECKSUM_OFFSET + U32_BYTES].copy_from_slice(&sum.to_le_bytes());
}

/// Open a save only if the untouched document re-serializes byte for byte and
/// its checksum verifies. A save the editor cannot reproduce exactly is refused
/// rather than edited with unknown consequences.
pub(crate) fn open_save_document(path: &Path) -> Result<SaSaveDocument, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    if bytes.len() != SA_SAVE_BYTES
    {
        return Err(AppError::Usage(format!(
            "{} is {} bytes, not the {SA_SAVE_BYTES}-byte GTA SA save this editor supports",
            path.display(),
            bytes.len()
        )));
    }
    let stored = u32_at(&bytes, SA_CHECKSUM_OFFSET).unwrap_or(u32::MAX);
    if additive_checksum(&bytes) != stored
    {
        return Err(AppError::Usage(format!(
            "{} has an invalid GTA SA checksum; refusing to edit it as a save",
            path.display()
        )));
    }
    let (name_offset, money_offset) = strict_edit_offsets(&bytes)
        .with_context(|| format!("inspect save framing {}", path.display()))?;
    let raw_name = &bytes[name_offset..name_offset + SA_NAME_BYTES];
    let name_end = raw_name
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "{} has an unterminated save name; refusing an ambiguous field edit",
                path.display()
            ))
        })?;
    let name = std::str::from_utf8(&raw_name[..name_end])
        .map_err(|err| {
            AppError::Usage(format!(
                "{} has a save name that is not UTF-8; refusing to rewrite it: {err}",
                path.display()
            ))
        })?
        .to_string();
    let money = i64::from(u32_at(&bytes, money_offset).unwrap_or_default() as i32);
    let mut round_trip = bytes.clone();
    rewrite_checksum(&mut round_trip);
    if round_trip != bytes
    {
        return Err(AppError::Usage(format!(
            "{} does not round-trip through the editor; refusing to derive from it",
            path.display()
        )));
    }
    let original_sha256 = sha256_file(path)?;
    return Ok(SaSaveDocument {
        source: path.to_path_buf(),
        original_sha256,
        original_name: name,
        original_money: money,
        bytes,
        name_offset,
        money_offset,
    });
}
