//! Inspection and derived editing of GTA San Andreas save files.
//!
//! Format facts (file size 0x31800, `BLOCK`-framed payloads, block 0 header,
//! block 1 script fields, block 15 money, trailing additive checksum) follow the
//! GTAMods format description. The editor only ever writes a *derived* file:
//! opening a save proves the untouched document round-trips byte for byte, the
//! bounded field edits are validated, the checksum is recalculated, and the
//! output is independently re-read before it is reported. The original path is
//! never opened for writing.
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

fn slot_from_name(path: &Path) -> Option<u8>
{
    let name = path.file_name()?.to_str()?;
    let slot = name.strip_prefix("GTASAsf")?.strip_suffix(".b")?;
    return slot.parse::<u8>().ok();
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

fn rewrite_checksum(bytes: &mut [u8])
{
    let sum = additive_checksum(bytes);
    bytes[SA_CHECKSUM_OFFSET..SA_CHECKSUM_OFFSET + U32_BYTES].copy_from_slice(&sum.to_le_bytes());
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

fn additive_checksum(bytes: &[u8]) -> u32
{
    return bytes[..SA_CHECKSUM_OFFSET]
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
}

impl SaSaveDocument
{
    pub(crate) fn name(&self) -> &str
    {
        let start = self.name_offset;
        let end = start.saturating_add(SA_NAME_BYTES);
        let raw = self.bytes.get(start..end).unwrap_or_default();
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        return std::str::from_utf8(raw.get(..end).unwrap_or_default()).unwrap_or_default();
    }

    pub(crate) fn money(&self) -> i64
    {
        return i64::from(
            u32_at(&self.bytes, self.money_offset).unwrap_or_default() as i32,
        );
    }

    /// Set the save name. The field has 100 bytes including the terminator, so
    /// at most 99 UTF-8 bytes are accepted; control characters are refused
    /// because the game's own name display does not define them.
    pub(crate) fn set_name(&mut self, name: &str) -> Result<(), AppError>
    {
        let name = name.trim();
        if name.is_empty()
        {
            return Err(AppError::Usage(
                "a save name cannot be empty".to_string(),
            ));
        }
        if name.len() >= SA_NAME_BYTES
        {
            return Err(AppError::Usage(format!(
                "save name is {} UTF-8 bytes; the field holds at most {}",
                name.len(),
                SA_NAME_BYTES.saturating_sub(1)
            )));
        }
        if name.chars().any(char::is_control)
        {
            return Err(AppError::Usage(
                "save name contains a control character".to_string(),
            ));
        }
        let field_end = self.name_offset.checked_add(SA_NAME_BYTES).ok_or_else(|| {
            AppError::Usage("save name field offset overflows the document".to_string())
        })?;
        let Some(field) = self.bytes.get_mut(self.name_offset..field_end) else {
            return Err(AppError::Usage(
                "save name field lies outside the document".to_string(),
            ));
        };
        field.fill(0);
        let Some(destination) = field.get_mut(..name.len()) else {
            return Err(AppError::Usage(
                "save name does not fit the field".to_string(),
            ));
        };
        destination.copy_from_slice(name.as_bytes());
        return Ok(());
    }

    /// Set the player's money. The stored field is a signed 32-bit value; the
    /// editor accepts the game's displayable non-negative range only.
    pub(crate) fn set_money(&mut self, money: i64) -> Result<(), AppError>
    {
        if !(0..=SA_MONEY_MAX).contains(&money)
        {
            return Err(AppError::Usage(format!(
                "money must be between 0 and {SA_MONEY_MAX}"
            )));
        }
        let value = i32::try_from(money).map_err(|err| {
            AppError::Usage(format!("money {money} does not fit the save's 32-bit field: {err}"))
        })?;
        let field_end = self.money_offset.checked_add(U32_BYTES).ok_or_else(|| {
            AppError::Usage("save money field offset overflows the document".to_string())
        })?;
        let Some(field) = self.bytes.get_mut(self.money_offset..field_end) else {
            return Err(AppError::Usage(
                "save money field lies outside the document".to_string(),
            ));
        };
        field.copy_from_slice(&value.to_le_bytes());
        return Ok(());
    }

    /// Serialize the edited document with a freshly calculated checksum.
    pub(crate) fn to_bytes(&self) -> Vec<u8>
    {
        let mut bytes = self.bytes.clone();
        rewrite_checksum(&mut bytes);
        return bytes;
    }

        /// Write the edited save to a new path, then independently reopen that path
    /// and confirm its checksum and semantic fields. The source is hashed again
    /// after the write; a change means the original was modified concurrently,
    /// which the editor reports rather than hides.
    pub(crate) fn write_derived(
        &self,
        output: &Path,
    ) -> Result<SaSaveEditReport, AppError>
    {
        // A bare file name names the working folder; its own parent is the
        // empty path, which is no directory.
        let output = &crate::reporting::absolute_path(output.to_path_buf());
        let source_canonical = fs::canonicalize(&self.source)
            .unwrap_or_else(|_| self.source.clone());
        let output_canonical = if output.exists()
        {
            return Err(AppError::Usage(format!(
                "derived save output already exists: {}; refusing to overwrite it",
                output.display()
            )));
        }
        else
        {
            let parent = output.parent().ok_or_else(|| {
                AppError::Usage(format!(
                    "derived save output has no parent directory: {}",
                    output.display()
                ))
            })?;
            if !parent.is_dir()
            {
                return Err(AppError::Usage(format!(
                    "derived save output directory does not exist: {}",
                    parent.display()
                )));
            }
            let file_name = output.file_name().ok_or_else(|| {
                AppError::Usage(format!(
                    "derived save output has no file name: {}",
                    output.display()
                ))
            })?;
            fs::canonicalize(parent)
                .map(|parent| parent.join(file_name))
                .map_err(|err| {
                    AppError::Usage(format!(
                        "resolve derived save directory {}: {err}",
                        parent.display()
                    ))
                })?
        };
        if output_canonical == source_canonical
        {
            return Err(AppError::Usage(format!(
                "refusing to write a derived save over its source {}",
                self.source.display()
            )));
        }
        if self.changes().is_empty()
        {
            return Err(AppError::Usage(
                "the derived save has no edits; nothing to write".to_string(),
            ));
        }
        let bytes = self.to_bytes();
        write_bytes_atomic(output, &bytes)?;
        let verified = (|| -> Result<(), AppError> {
            let reopened = open_save_document(output).with_context(|| {
                format!("verify derived save {}", output.display())
            })?;
            if reopened.name() != self.name() || reopened.money() != self.money()
            {
                return Err(AppError::Tool(format!(
                    "derived save {} did not preserve the edited fields",
                    output.display()
                )));
            }
            let source_now = sha256_file(&self.source)?;
            if source_now != self.original_sha256
            {
                return Err(AppError::Tool(format!(
                    "source save {} changed while the derived save was written; the original was not modified by this editor, but its identity is no longer the one read",
                    self.source.display()
                )));
            }
            return Ok(());
        })();
        if let Err(err) = verified
        {
            // A derived file that did not verify is not left behind as if it
            // were a usable artifact. A failed cleanup is reported alongside
            // the verification error.
            if let Err(cleanup) = fs::remove_file(output)
            {
                return Err(AppError::Tool(format!(
                    "{err}; the unverified derived save {} could not be removed: {cleanup}",
                    output.display()
                )));
            }
            return Err(err);
        }
        return Ok(SaSaveEditReport {
            source: self.source.display().to_string(),
            output: output.display().to_string(),
            source_sha256: self.original_sha256.clone(),
            output_sha256: sha256_file(output)?,
            changes: self.changes(),
        });
    }

    fn changes(&self) -> Vec<String>
    {
        let mut changes = Vec::new();
        if self.name() != self.original_name
        {
            changes.push(format!(
                "name: {:?} -> {:?}",
                self.original_name,
                self.name()
            ));
        }
        if self.money() != self.original_money
        {
            changes.push(format!(
                "money: {} -> {}",
                self.original_money,
                self.money()
            ));
        }
        return changes;
    }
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
        bytes[offset..offset + BLOCK_MARKER_BYTES].copy_from_slice(b"BLOCK");
        let start = offset + BLOCK_MARKER_BYTES;
        bytes[start..start + payload.len()].copy_from_slice(payload);
        return start;
    };
    let mut header = vec![0u8; BLOCK_0_BYTES];
    header[..U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
    header[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(b"TEST");
    write_block(&mut bytes, 0, &header);
    let block_1 = BLOCK_1_MARKER;
    let mut script = vec![0u8; U32_BYTES + SCRIPT_GLOBAL_AREA_BYTES];
    script[..U32_BYTES].copy_from_slice(&0u32.to_le_bytes());
    script[U32_BYTES + ON_MISSION_ADDRESS_OFFSET..U32_BYTES + ON_MISSION_ADDRESS_END].copy_from_slice(&0u32.to_le_bytes());
    script[U32_BYTES + MISSION_COUNT_OFFSET..U32_BYTES + MISSION_COUNT_END].copy_from_slice(&missions.to_le_bytes());
    write_block(&mut bytes, block_1, &script);
    let mut offset = block_1 + BLOCK_MARKER_BYTES + script.len();
    for _ in FIRST_EMPTY_BLOCK_INDEX..BLOCK_15_INDEX
    {
        write_block(&mut bytes, offset, &[0u8; EMPTY_BLOCK_PAYLOAD_BYTES]);
        offset += BLOCK_MARKER_BYTES + EMPTY_BLOCK_PAYLOAD_BYTES;
    }
    let mut player = vec![0u8; BLOCK_15_PAYLOAD_BYTES];
    player[..U32_BYTES].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
    player[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(&money.to_le_bytes());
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

    /// Fixture values: the save under judgment is what these name.
    const SAMPLE_MONEY: i32 = 123_456;
    const SAMPLE_MISSIONS: u32 = 41;
    const EDITED_MONEY: i32 = 654_321;
    const BROKEN_MONEY: i32 = 1_000;
    const BROKEN_MISSIONS: u32 = 1;
    const SAMPLE_SLOT: u8 = 2;
    /// The name and money edits the fixture makes.
    const EXPECTED_EDIT_CHANGES: usize = 2;

    #[test]
    fn edits_a_checksum_valid_save_into_a_verified_derived_file()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-edit-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("GTASAsf2.b");
        let original = sample_save(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(&source, &original).fixture("write save");

        let mut document = open_save_document(&source).fixture("open");
        assert_eq!(document.name(), "TEST");
        assert_eq!(document.money(), i64::from(SAMPLE_MONEY));
        assert_eq!(
            document.to_bytes(),
            original,
            "an unchanged document must round-trip byte for byte"
        );
        assert!(document.write_derived(&root.join("unchanged.b")).is_err());

        document.set_name("After the heist").fixture("name");
        document.set_money(i64::from(EDITED_MONEY)).fixture("money");
        let output = root.join("GTASAsf3.b");
        let report = document.write_derived(&output).fixture("write derived");
        assert_eq!(report.changes.len(), EXPECTED_EDIT_CHANGES);
        assert_eq!(
            fs::read(&source).fixture("source"),
            original,
            "the source save is never modified"
        );
        let derived = inspect_save_file(&output).fixture("inspect derived");
        assert!(derived.checksum_ok);
        assert_eq!(derived.save_name.as_deref(), Some("After the heist"));
        assert_eq!(derived.money, Some(i64::from(EDITED_MONEY)));
        assert_eq!(derived.mission_count, Some(SAMPLE_MISSIONS));
        assert_ne!(report.source_sha256, report.output_sha256);

        // A second write to the same derived path refuses to clobber it.
        assert!(document.write_derived(&output).is_err());
        // Bounded field edits.
        assert!(document.set_name(&"x".repeat(SA_NAME_BYTES)).is_err());
        assert!(document.set_name("bad\nname").is_err());
        assert!(document.set_money(-1).is_err());
        assert!(document.set_money(SA_MONEY_MAX + 1).is_err());
        // The source can never be chosen as the output.
        let mut same = open_save_document(&source).fixture("reopen");
        same.set_name("Other").fixture("name");
        assert!(same.write_derived(&source).is_err());

        // Editing refuses a save whose fixed block-1 framing is wrong, even if
        // a marker scan could still find a later player-info candidate.
        let mut broken = sample_save(BROKEN_MONEY, BROKEN_MISSIONS);
        broken[BLOCK_1_MARKER] = b'X';
        rewrite_checksum(&mut broken);
        let broken_path = root.join("broken.b");
        fs::write(&broken_path, broken).fixture("broken save");
        let error = open_save_document(&broken_path).expect_err("bad framing");
        assert!(format!("{error}").contains("block 1 marker"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn reads_money_missions_and_checksum()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-inspect-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("GTASAsf2.b");
        let sample_save_value = sample_save(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(&path, sample_save_value).fixture("write save");
        let info = inspect_save_file(&path).fixture("inspect");
        assert!(info.checksum_ok);
        assert_eq!(info.slot, Some(SAMPLE_SLOT));
        assert_eq!(info.version, 1);
        assert_eq!(info.save_name.as_deref(), Some("TEST"));
        assert_eq!(info.money, Some(i64::from(SAMPLE_MONEY)));
        assert_eq!(info.mission_count, Some(SAMPLE_MISSIONS));
        assert!(info.block_markers >= CANONICAL_BLOCK_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn sample_save(money: i32, missions: u32) -> Vec<u8>
    {
        let mut bytes = vec![0u8; SA_SAVE_BYTES];
        let mut write_block = |offset: usize, payload: &[u8]| {
            bytes[offset..offset + BLOCK_MARKER_BYTES].copy_from_slice(b"BLOCK");
            let start = offset + BLOCK_MARKER_BYTES;
            bytes[start..start + payload.len()].copy_from_slice(payload);
            return start;
        };
        // Block 0: version + name.
        let mut header = vec![0u8; BLOCK_0_BYTES];
        header[..U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
        header[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(b"TEST");
        write_block(0, &header);
        // Block 1: no globals, then the script section fields.
        let block_1 = BLOCK_1_MARKER;
        let mut script = vec![0u8; U32_BYTES + SCRIPT_GLOBAL_AREA_BYTES];
        script[..U32_BYTES].copy_from_slice(&0u32.to_le_bytes());
        script[U32_BYTES + ON_MISSION_ADDRESS_OFFSET..U32_BYTES + ON_MISSION_ADDRESS_END].copy_from_slice(&0u32.to_le_bytes());
        script[U32_BYTES + MISSION_COUNT_OFFSET..U32_BYTES + MISSION_COUNT_END].copy_from_slice(&missions.to_le_bytes());
        write_block(block_1, &script);
        // Blocks 2..14 get a minimal marker; block 15 carries money.
        let mut offset = block_1 + BLOCK_MARKER_BYTES + script.len();
        for _ in FIRST_EMPTY_BLOCK_INDEX..BLOCK_15_INDEX
        {
            write_block(offset, &[0u8; EMPTY_BLOCK_PAYLOAD_BYTES]);
            offset += BLOCK_MARKER_BYTES + EMPTY_BLOCK_PAYLOAD_BYTES;
        }
        let mut player = vec![0u8; BLOCK_15_PAYLOAD_BYTES];
        player[..U32_BYTES].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
        player[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(&money.to_le_bytes());
        write_block(offset, &player);
        let sum = bytes[..SA_CHECKSUM_OFFSET]
            .iter()
            .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
        bytes[SA_CHECKSUM_OFFSET..].copy_from_slice(&sum.to_le_bytes());
        return bytes;
    }
}
