
/// Extract one entry to a derived file. The archive's sector padding is
/// preserved because `VER2` does not record an unpadded length.
pub(crate) fn extract_img_entry(
    source: &Path,
    entry_name: &str,
    output: &Path,
) -> Result<ImgEntryReport, AppError>
{
    let (_, entries) = read_directory(source)?;
    let entry = find_entry(&entries, entry_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "IMG {} has no entry named `{entry_name}`",
            source.display()
        ))
    })?;
    let output = new_output_path(source, output)?;
    let temporary = temporary_sibling(&output);
    let result = (|| -> Result<(), AppError> {
        let mut source_file = fs::File::open(source)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut writer = BufWriter::new(file);
        copy_range(
            &mut source_file,
            &mut writer,
            entry.data_offset(),
            entry.bytes(),
        )?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        return Ok(());
    })();
    if let Err(err) = result
    {
        let _ = fs::remove_file(&temporary);
        return Err(err);
    }
    fs::rename(&temporary, &output)?;
    let expected = entry_range_sha256(source, entry)?;
    let actual = sha256_file(&output)?;
    if actual != expected
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || fs::metadata(&output).map(|metadata| metadata.len()).unwrap_or(0)
            != entry.bytes()
    {
        let _ = fs::remove_file(&output);
        return Err(AppError::Tool(format!(
            "extracted IMG entry `{}` does not match its source bytes; the derived file was removed",
            entry.name
        )));
    }
    return Ok(ImgEntryReport {
        source: source.display().to_string(),
        output: output.display().to_string(),
        entry: entry.name.clone(),
        bytes: entry.bytes(),
        sha256: actual,
    });
}

/// Structural verification of a VER2 archive: bounds, names, duplicate names
/// and overlapping data ranges.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgVerification
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: usize,
    pub(crate) valid: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) out_of_bounds: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) empty_names: Vec<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) duplicate_names: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) overlaps: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Verify every structural invariant the manager relies on before it will
/// transform an archive. Unlike a transformation, this reports all problems
/// rather than refusing at the first one.
pub(crate) fn verify_img_archive(path: &Path) -> Result<ImgVerification, AppError>
{
    let (file_bytes, entries) = read_directory_lenient(path)?;
    let mut out_of_bounds = Vec::new();
    let mut empty_names = Vec::new();
    let mut ranges = Vec::new();
    for (index, entry) in entries.iter().enumerate()
    {
        if entry.name.is_empty()
        {
            empty_names.push(index);
        }
        let end = entry.data_offset().saturating_add(entry.bytes());
        if end > file_bytes
        {
            out_of_bounds.push(format!(
                "{}: {}..{} exceeds {file_bytes}",
                entry.name,
                entry.data_offset(),
                end
            ));
        }
        if entry.bytes() > 0
        {
            ranges.push((
                entry.data_offset(),
                end,
                entry.name.clone(),
                index,
            ));
        }
    }
    let mut counted = std::collections::BTreeMap::<String, Vec<String>>::new();
    for entry in &entries
    {
        counted
            .entry(entry.name.to_ascii_lowercase())
            .or_default()
            .push(entry.name.clone());
    }
    let duplicate_names = counted
        .into_iter()
        .filter(|(_, names)| names.len() > 1)
        .map(|(_, names)| names.join(", "))
        .collect::<Vec<_>>();
    ranges.sort_by_key(|(start, end, _, index)| (*start, *end, *index));
    let mut overlaps = Vec::new();
    let mut previous: Option<(u64, String)> = None;
    for (start, end, name, _) in ranges
    {
        if let Some((previous_end, previous_name)) = &previous
            && start < *previous_end
        {
            overlaps.push(format!(
                "`{name}` starts at {start}, inside `{previous_name}` ending at {previous_end}"
            ));
        }
        if previous
            .as_ref()
            .map(|(previous_end, _)| end > *previous_end)
            .unwrap_or(true)
        {
            previous = Some((end, name));
        }
    }
    let valid = out_of_bounds.is_empty()
        && empty_names.is_empty()
        && duplicate_names.is_empty()
        && overlaps.is_empty();
    let mut notes = Vec::new();
    if entries.is_empty()
    {
        notes.push("archive has no entries".to_string());
    }
    notes.push(
        "VER2 does not record an unpadded length; each entry's sector range is its identity"
            .to_string(),
    );
    return Ok(ImgVerification {
        file: path.display().to_string(),
        file_bytes,
        entries: entries.len(),
        valid,
        out_of_bounds,
        empty_names,
        duplicate_names,
        overlaps,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the archive under judgment is what these name.
    const SAMPLE_ENTRY_COUNT: u32 = 2;
    const SECOND_SECTOR: u32 = 2;
    const SAMPLE_SECTORS: u16 = 2;
    const SAMPLE_ARCHIVE_SECTORS: usize = 4;
    const SAMPLE_PAYLOAD_BYTES: usize = 10;
    const SAMPLE_LIMIT: usize = 10;
    const SAMPLE_NAME_BYTES: usize = 9;
    const REPLACEMENT_BYTES: usize = 19;
    const ADDED_ENTRY_COUNT: u32 = 3;
    const SAMPLE_ENTRY_BYTES: u64 = 2 * SECTOR_BYTES;
    const SECOND_SECTOR_START: usize = 2 * SECTOR_BYTES as usize;

    #[test]
    fn transforms_a_derived_img_and_preserves_every_other_entry()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-transform-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("gta3.img");
        let original = sample_img();
        fs::write(&source, &original).fixture("write img");

        let extracted = root.join("alpha.bin");
        let report = extract_img_entry(&source, "ALPHA.DFF", &extracted)
            .fixture("extract entry");
        assert_eq!(report.bytes, SECTOR_BYTES);
        let alpha = fs::read(&extracted).fixture("read extracted");
        assert_eq!(&alpha[..SAMPLE_PAYLOAD_BYTES], b"alpha-data");
        assert!(alpha[SAMPLE_PAYLOAD_BYTES..].iter().all(|byte| *byte == 0));

        let payload = root.join("replacement.bin");
        fs::write(&payload, b"replacement-payload").fixture("payload");
        let output = root.join("derived.img");
        let report = replace_img_entry(&source, "alpha.dff", &payload, &output)
            .fixture("replace entry");
        assert!(report.replaced);
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(report.sectors, 1);
        assert_eq!(
            fs::read(&source).fixture("source"),
            original,
            "the source archive is never modified"
        );
        let info = inspect_img_archive(&output, SAMPLE_LIMIT, None).fixture("inspect derived");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(info.out_of_bounds, 0);
        let beta = extract_img_entry(&output, "beta.txd", &root.join("beta.bin"))
            .fixture("extract beta");
        assert_eq!(
            fs::read(root.join("beta.bin")).fixture("beta"),
            original[SECOND_SECTOR_START..SECOND_SECTOR_START + SAMPLE_ENTRY_BYTES as usize].to_vec(),
            "the untouched entry's bytes are preserved"
        );
        assert!(beta.bytes > 0);
        let transformed = extract_img_entry(&output, "alpha.dff", &root.join("new-alpha.bin"))
            .fixture("extract new alpha");
        assert!(transformed.bytes > 0);
        let new_alpha = fs::read(root.join("new-alpha.bin")).fixture("new alpha");
        assert_eq!(&new_alpha[..REPLACEMENT_BYTES], b"replacement-payload");

        // Adding a new entry appends it without disturbing the existing two.
        let added = root.join("added.img");
        let report = replace_img_entry(&output, "gamma.txd", &payload, &added)
            .fixture("add entry");
        assert!(!report.replaced);
        assert_eq!(report.entries, ADDED_ENTRY_COUNT);
        let info = inspect_img_archive(&added, SAMPLE_LIMIT, None).fixture("inspect added");
        assert_eq!(info.entries, ADDED_ENTRY_COUNT);
        extract_img_entry(&added, "beta.txd", &root.join("added-beta.bin"))
            .fixture("beta still present");

        // Removing an entry rebuilds the archive and preserves the others.
        let removed = root.join("removed.img");
        let report = remove_img_entry(&added, "beta.txd", &removed)
            .fixture("remove entry");
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT);
        let info = inspect_img_archive(&removed, SAMPLE_LIMIT, None).fixture("inspect removed");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert!(
            info.sample
                .iter()
                .all(|entry| !entry.name.eq_ignore_ascii_case("beta.txd"))
        );
        extract_img_entry(&removed, "alpha.dff", &root.join("removed-alpha.bin"))
            .fixture("alpha still present");
        assert!(extract_img_entry(&removed, "beta.txd", &root.join("x.bin")).is_err());

        // Existing outputs are never overwritten, and a corrupt directory is
        // refused rather than transformed.
        assert!(replace_img_entry(&source, "alpha.dff", &payload, &output).is_err());
        let corrupt = root.join("corrupt.img");
        let mut bytes = sample_img();
        bytes[HEADER_BYTES..HEADER_BYTES + U32_BYTES].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&corrupt, bytes).fixture("corrupt img");
        assert!(replace_img_entry(&corrupt, "alpha.dff", &payload, &root.join("x.img")).is_err());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verifies_structure_and_reports_every_problem()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-verify-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("gta3.img");
        fs::write(&path, sample_img()).fixture("img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(report.valid, "{report:?}");
        assert_eq!(report.entries, SAMPLE_ENTRY_COUNT as usize);
        assert!(report.out_of_bounds.is_empty());

        // Make the second entry overlap the first and reuse its name.
        let mut bytes = sample_img();
        let second = HEADER_BYTES + ENTRY_BYTES;
        bytes[second..second + U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
        let mut name = [0u8; NAME_BYTES];
        name[..SAMPLE_NAME_BYTES].copy_from_slice(b"alpha.dff");
        bytes[second + ENTRY_NAME_AT..second + ENTRY_NAME_AT + NAME_BYTES].copy_from_slice(&name);
        fs::write(&path, &bytes).fixture("corrupt img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(!report.valid);
        assert_eq!(report.duplicate_names.len(), 1, "{report:?}");
        assert_eq!(report.overlaps.len(), 1, "{report:?}");
        assert_eq!(report.empty_names.len(), 0);

        // A data range beyond the file is reported, not stopped at.
        bytes[second..second + U32_BYTES].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, &bytes).fixture("out of bounds img");
        let report = verify_img_archive(&path).fixture("verify");
        assert!(!report.valid);
        assert_eq!(report.out_of_bounds.len(), 1, "{report:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn lists_entries_and_filters_names()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("gta3.img");
        fs::write(&path, sample_img()).fixture("write img");
        let info = inspect_img_archive(&path, SAMPLE_LIMIT, None).fixture("inspect");
        assert_eq!(info.entries, SAMPLE_ENTRY_COUNT);
        assert_eq!(info.sample.len(), SAMPLE_ENTRY_COUNT as usize);
        assert_eq!(info.sample[0].name, "alpha.dff");
        assert_eq!(info.sample[0].bytes, SECTOR_BYTES);
        assert_eq!(info.sample[1].bytes, SAMPLE_ENTRY_BYTES);
        assert_eq!(info.out_of_bounds, 0);

        let filtered = inspect_img_archive(&path, SAMPLE_LIMIT, Some("BETA")).fixture("filter");
        assert_eq!(filtered.sample.len(), 1);
        assert_eq!(filtered.sample[0].name, "beta.txd");
        assert_eq!(filtered.matched, 1);
        assert_eq!(filtered.filter.as_deref(), Some("beta"));

        let limited = inspect_img_archive(&path, 1, None).fixture("limit");
        assert_eq!(limited.sample.len(), 1);
        assert_eq!(limited.listed, 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn sample_img() -> Vec<u8>
    {
        let entries = SAMPLE_ENTRY_COUNT;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(VER2_MAGIC);
        bytes.extend_from_slice(&entries.to_le_bytes());
        let mut entry = |offset: u32, sectors: u16, name: &str| {
            bytes.extend_from_slice(&offset.to_le_bytes());
            bytes.extend_from_slice(&sectors.to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes());
            let mut raw = [0u8; NAME_BYTES];
            raw[..name.len()].copy_from_slice(name.as_bytes());
            bytes.extend_from_slice(&raw);
        };
        entry(1, 1, "alpha.dff");
        entry(SECOND_SECTOR, SAMPLE_SECTORS, "beta.txd");
        bytes.resize(SAMPLE_ARCHIVE_SECTORS * SECTOR_BYTES as usize, 0);
        bytes[SECTOR_BYTES as usize..SECTOR_BYTES as usize + SAMPLE_PAYLOAD_BYTES]
            .copy_from_slice(b"alpha-data");
        bytes[SECOND_SECTOR_START..SECOND_SECTOR_START + SAMPLE_PAYLOAD_BYTES]
            .copy_from_slice(b"beta-data!");
        return bytes;
    }
}
