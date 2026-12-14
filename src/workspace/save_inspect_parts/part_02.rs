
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
