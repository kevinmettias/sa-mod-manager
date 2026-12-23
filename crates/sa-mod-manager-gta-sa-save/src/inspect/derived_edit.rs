//! Opening a checksum-valid save for bounded name and money edits and writing a verified derived copy.

use super::{Serialize, Path, AppError, ErrorContext, fs, SA_SAVE_BYTES, u32_at, SA_CHECKSUM_OFFSET, additive_checksum, SA_NAME_BYTES, rewrite_checksum, sha256_file, BLOCK_MARKER_BYTES, BLOCK_MARKER, BLOCK_1_MARKER, U32_BYTES, block_payload_offsets, BLOCK_15_SIZE, BLOCK_15_HEADER_BYTES, BLOCK_15_INDEX, PathBuf, SA_MONEY_MAX, write_bytes_atomic};

/// Open a save only if the untouched document re-serializes byte for byte and
/// its checksum verifies. A save the editor cannot reproduce exactly is refused
/// rather than edited with unknown consequences.
pub fn open_save_document(path: &Path) -> Result<SaSaveDocument, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    let mut document = open_save_document_bytes(bytes, &path.display().to_string())?;
    document.source = path.to_path_buf();
    document.original_sha256 = sha256_file(path)?;
    return Ok(document);
}

/// Open a save from its bytes, with `label` used in error messages.
pub fn open_save_document_bytes(bytes: Vec<u8>, label: &str) -> Result<SaSaveDocument, AppError>
{
    let path = Path::new(label);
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
    let raw_name = name_offset
        .checked_add(SA_NAME_BYTES)
        .and_then(|field_end| bytes.get(name_offset..field_end))
        .ok_or_else(|| {
            AppError::Usage(format!(
                "{} has a save name field outside the document",
                path.display()
            ))
        })?;
    let name_bytes = raw_name
        .iter()
        .position(|byte| *byte == 0)
        .and_then(|name_end| raw_name.get(..name_end))
        .ok_or_else(|| {
            AppError::Usage(format!(
                "{} has an unterminated save name; refusing an ambiguous field edit",
                path.display()
            ))
        })?;
    let name = std::str::from_utf8(name_bytes)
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
    return Ok(SaSaveDocument {
        source: path.to_path_buf(),
        original_sha256: String::new(),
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
pub(super) fn strict_edit_offsets(bytes: &[u8]) -> Result<(usize, usize), AppError>
{
    if bytes.len() != SA_SAVE_BYTES || !bytes.starts_with(BLOCK_MARKER)
    {
        return Err(AppError::Usage(
            "save does not begin with a BLOCK-framed header".to_string(),
        ));
    }
    if bytes.get(BLOCK_1_MARKER..BLOCK_1_MARKER + BLOCK_MARKER_BYTES) != Some(BLOCK_MARKER.as_slice())
    {
        return Err(AppError::Usage(format!(
            "block 1 marker is not at its fixed position {BLOCK_1_MARKER:#x}; refusing to infer offsets from marker scans"
        )));
    }
    let block_0_payload = BLOCK_MARKER_BYTES;
    let name_offset = block_0_payload + U32_BYTES;
    if name_offset
        .checked_add(SA_NAME_BYTES)
        .is_none_or(|name_end| name_end > BLOCK_1_MARKER)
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
                && start
                    .checked_add(BLOCK_15_HEADER_BYTES)
                    .is_some_and(|header_end| header_end <= SA_CHECKSUM_OFFSET)
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    candidates.dedup();
    let preferred = payloads
        .get(BLOCK_15_INDEX)
        .copied()
        .filter(|start| candidates.contains(start));
    let money_block = match (preferred, candidates.as_slice())
    {
        (Some(start), _) | (None, &[start]) => start,
        (None, []) =>
        {
            return Err(AppError::Usage(
                "save has no player-info block to edit".to_string(),
            ));
        }
        (None, several) =>
        {
            return Err(AppError::Usage(format!(
                "save has {} possible player-info blocks; refusing an ambiguous edit",
                several.len()
            )));
        }
    };
    let money_offset = money_block.checked_add(U32_BYTES).ok_or_else(|| {
        AppError::Usage("save money field offset overflows the document".to_string())
    })?;
    return Ok((name_offset, money_offset));
}

/// A checksum-valid GTA SA save opened for bounded semantic edits. The bytes
/// are held in memory; the source file is never written.
#[derive(Clone, Debug)]
pub struct SaSaveDocument
{
    pub(super) source: PathBuf,
    pub(super) original_sha256: String,
    pub(super) original_name: String,
    pub(super) original_money: i64,
    pub(super) bytes: Vec<u8>,
    pub(super) name_offset: usize,
    pub(super) money_offset: usize,
}

/// What a derived save changed, and the hashes that identify both sides.
#[derive(Clone, Debug, Serialize)]
pub struct SaSaveEditReport
{
    pub source: String,
    pub output: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub changes: Vec<String>,
}

impl SaSaveDocument
{
    pub fn name(&self) -> &str
    {
        let start = self.name_offset;
        let end = start.saturating_add(SA_NAME_BYTES);
        let raw = self.bytes.get(start..end).unwrap_or_default();
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        return std::str::from_utf8(raw.get(..end).unwrap_or_default()).unwrap_or_default();
    }

    pub fn money(&self) -> i64
    {
        return i64::from(
            u32_at(&self.bytes, self.money_offset).unwrap_or_default() as i32,
        );
    }

    /// Set the save name. The field has 100 bytes including the terminator, so
    /// at most 99 UTF-8 bytes are accepted; control characters are refused
    /// because the game's own name display does not define them.
    pub fn set_name(&mut self, name: &str) -> Result<(), AppError>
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
    pub fn set_money(&mut self, money: i64) -> Result<(), AppError>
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
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let mut bytes = self.bytes.clone();
        rewrite_checksum(&mut bytes);
        return bytes;
    }

        /// Write the edited save to a new path, then independently reopen that path
    /// and confirm its checksum and semantic fields. The source is hashed again
    /// after the write; a change means the original was modified concurrently,
    /// which the editor reports rather than hides.
    pub fn write_derived(
        &self,
        output: &Path,
    ) -> Result<SaSaveEditReport, AppError>
    {
        // A bare file name names the working folder; its own parent is the
        // empty path, which is no directory.
        let output = &super::absolute_path(output.to_path_buf());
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

    pub(super) fn changes(&self) -> Vec<String>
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
