use super::*;
use crate::edit_plan::{EditSegment, EntryFile, plan_edits};

/// Unwrap a fixture value or fail the test with the fixture context.
trait FixtureValue<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped;
}

impl<Unwrapped, Failure: std::fmt::Debug> FixtureValue<Unwrapped> for Result<Unwrapped, Failure>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Ok(value) => value,
            Err(err) => panic!("{what}: {err:?}"),
        };
    }
}

impl<Unwrapped> FixtureValue<Unwrapped> for Option<Unwrapped>
{
    fn fixture(self, what: &str) -> Unwrapped
    {
        return match self
        {
            Some(value) => value,
            None => panic!("{what}"),
        };
    }
}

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
const FIRST_SECTOR_START: usize = SECTOR_BYTES as usize;
const SECOND_SECTOR_START: usize = 2 * SECTOR_BYTES as usize;
const SECOND_ENTRY_END: usize = SECOND_SECTOR_START + SAMPLE_ENTRY_BYTES as usize;
const SAMPLE_ARCHIVE_BYTES: usize = SAMPLE_ARCHIVE_SECTORS * SECTOR_BYTES as usize;
/// Where the second directory entry, and its name field, start.
const SECOND_ENTRY_AT: usize = HEADER_BYTES + ENTRY_BYTES;
const SECOND_NAME_AT: usize = SECOND_ENTRY_AT + ENTRY_NAME_AT;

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
    let (alpha_payload, alpha_padding) = alpha
        .split_at_checked(SAMPLE_PAYLOAD_BYTES)
        .fixture("the extracted entry holds the sample payload");
    assert_eq!(alpha_payload, b"alpha-data");
    assert!(alpha_padding.iter().all(|byte| *byte == 0));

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
        original
            .get(SECOND_SECTOR_START..SECOND_ENTRY_END)
            .fixture("the sample archive holds the second entry")
            .to_vec(),
        "the untouched entry's bytes are preserved"
    );
    assert!(beta.bytes > 0);
    let transformed = extract_img_entry(&output, "alpha.dff", &root.join("new-alpha.bin"))
        .fixture("extract new alpha");
    assert!(transformed.bytes > 0);
    let new_alpha = fs::read(root.join("new-alpha.bin")).fixture("new alpha");
    assert_eq!(
        new_alpha.get(..REPLACEMENT_BYTES).fixture("the new entry holds the replacement"),
        b"replacement-payload"
    );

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
    bytes
        .get_mut(HEADER_BYTES..HEADER_BYTES + U32_BYTES)
        .fixture("the first entry's offset field")
        .copy_from_slice(&u32::MAX.to_le_bytes());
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
    bytes
        .get_mut(SECOND_ENTRY_AT..SECOND_ENTRY_AT + U32_BYTES)
        .fixture("the second entry's offset field")
        .copy_from_slice(&1u32.to_le_bytes());
    let mut name = [0u8; NAME_BYTES];
    name[..SAMPLE_NAME_BYTES].copy_from_slice(b"alpha.dff");
    bytes
        .get_mut(SECOND_NAME_AT..SECOND_NAME_AT + NAME_BYTES)
        .fixture("the second entry's name field")
        .copy_from_slice(&name);
    fs::write(&path, &bytes).fixture("corrupt img");
    let report = verify_img_archive(&path).fixture("verify");
    assert!(!report.valid);
    assert_eq!(report.duplicate_names.len(), 1, "{report:?}");
    assert_eq!(report.overlaps.len(), 1, "{report:?}");
    assert_eq!(report.empty_names.len(), 0);

    // A data range beyond the file is reported, not stopped at.
    bytes
        .get_mut(SECOND_ENTRY_AT..SECOND_ENTRY_AT + U32_BYTES)
        .fixture("the second entry's offset field")
        .copy_from_slice(&u32::MAX.to_le_bytes());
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
    let [alpha, beta] = info.sample.as_slice() else
    {
        panic!("expected the two sample entries, got {:?}", info.sample);
    };
    assert_eq!(alpha.name, "alpha.dff");
    assert_eq!(alpha.bytes, SECTOR_BYTES);
    assert_eq!(beta.bytes, SAMPLE_ENTRY_BYTES);
    assert_eq!(info.out_of_bounds, 0);

    let filtered = inspect_img_archive(&path, SAMPLE_LIMIT, Some("BETA")).fixture("filter");
    assert_eq!(filtered.sample.len(), 1);
    let [matched] = filtered.sample.as_slice() else
    {
        panic!("expected one filtered entry, got {:?}", filtered.sample);
    };
    assert_eq!(matched.name, "beta.txd");
    assert_eq!(filtered.matched, 1);
    assert_eq!(filtered.filter.as_deref(), Some("beta"));

    let limited = inspect_img_archive(&path, 1, None).fixture("limit");
    assert_eq!(limited.sample.len(), 1);
    assert_eq!(limited.listed, 1);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Carry a plan out the way the host does.
fn carried_out(plan: &plan::ArchivePlan, source: &[u8], payload: &[u8]) -> Vec<u8>
{
    let mut bytes = plan.prefix.clone();
    for segment in &plan.segments
    {
        let start = usize::try_from(segment.offset).fixture("a segment offset");
        let length = usize::try_from(segment.length).fixture("a segment length");
        let from = match segment.kind
        {
            "source" => source,
            "payload" => payload,
            _ =>
            {
                bytes.resize(bytes.len().saturating_add(length), 0);
                continue;
            }
        };
        let end = start.saturating_add(length);
        bytes.extend_from_slice(from.get(start..end).fixture("a segment inside its file"));
    }
    return bytes;
}

#[test]
fn a_planned_replacement_is_the_archive_the_native_writer_makes()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-img-plan-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("fixture");
    let source = root.join("gta3.img");
    let original = sample_img();
    fs::write(&source, &original).fixture("write img");
    let alpha = original.get(FIRST_SECTOR_START..SECOND_SECTOR_START).fixture("the first entry");
    let two_sectors = SAMPLE_ENTRY_BYTES as usize;

    // Smaller, equal and larger than the entry's two sectors, and a new one.
    for (index, (entry, size, sectors)) in [
        ("BETA.txd", 700, 1),
        ("beta.txd", two_sectors, SAMPLE_SECTORS),
        ("beta.txd", two_sectors + 1, SAMPLE_SECTORS + 1),
        ("gamma.dff", 3000, SAMPLE_SECTORS),
    ]
    .into_iter()
    .enumerate()
    {
        let payload = root.join("payload.bin");
        let bytes = vec![0xA5u8; size];
        fs::write(&payload, &bytes).fixture("write payload");
        let written = root.join(format!("written-{index}.img"));
        replace_img_entry(&source, entry, &payload, &written).fixture("replace natively");
        let planned = plan::plan_replace(&source, entry, size as u64).fixture("plan");
        let derived = carried_out(&planned, &original, &bytes);
        assert_eq!(derived, fs::read(&written).fixture("read written"), "{entry} of {size} bytes");

        let info = inspect_img_archive(&written, SAMPLE_LIMIT, None).fixture("inspect");
        assert_eq!(info.out_of_bounds, 0);
        let changed = info
            .sample
            .iter()
            .find(|listed| return listed.name.eq_ignore_ascii_case(entry))
            .fixture("the entry is listed");
        assert_eq!((changed.streaming_sectors, changed.archive_sectors), (sectors, 0), "{entry}");
        extract_img_entry(&written, "alpha.dff", &root.join(format!("alpha-{index}.bin")))
            .fixture("extract alpha");
        assert_eq!(fs::read(root.join(format!("alpha-{index}.bin"))).fixture("read alpha"), alpha);
    }
    fs::remove_dir_all(&root).fixture("clean up");
}

#[test]
fn entries_written_in_one_plan_are_the_archive_one_write_after_another_makes()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-img-edits-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("fixture");
    let source = root.join("gta3.img");
    let original = sample_img();
    fs::write(&source, &original).fixture("write img");
    let files: [(&str, Vec<u8>); 4] = [
        ("gamma.dff", vec![0x31; 3000]),
        ("BETA.txd", vec![0x32; SAMPLE_ENTRY_BYTES as usize + 1]),
        ("delta.dff", vec![0x33; 10]),
        ("alpha.dff", vec![0x34; 5]),
    ];
    let mut written = source.clone();
    for (index, (entry, bytes)) in files.iter().enumerate()
    {
        let payload = root.join("payload.bin");
        fs::write(&payload, bytes).fixture("write payload");
        let next = root.join(format!("written-{index}.img"));
        replace_img_entry(&written, entry, &payload, &next).fixture("replace natively");
        written = next;
    }

    let asked_for: Vec<EntryFile<'_>> = files
        .iter()
        .map(|(entry, bytes)| return EntryFile { entry, bytes: bytes.len() as u64 })
        .collect();
    let planned = plan_edits(&source, &asked_for).fixture("plan");
    let mut derived = planned.prefix.clone();
    for segment in &planned.segments
    {
        match *segment
        {
            EditSegment::Source { offset, length } =>
            {
                let range = offset as usize..offset.saturating_add(length) as usize;
                derived.extend_from_slice(original.get(range).fixture("the segment lies in the source"));
            }
            EditSegment::File { file, .. } =>
            {
                let (_, bytes) = files.get(file).fixture("the segment names an edited file");
                derived.extend_from_slice(bytes);
            }
            EditSegment::Zero { length } => derived.resize(derived.len() + length as usize, 0),
        }
    }
    assert!(derived == fs::read(&written).fixture("read written"), "the archives differ");
    let edited: Vec<(&str, bool)> =
        planned.edited.iter().map(|entry| return (entry.name.as_str(), entry.replaced)).collect();
    assert_eq!(edited, [("gamma.dff", false), ("beta.txd", true), ("delta.dff", false), ("alpha.dff", true)]);

    let twice = [EntryFile { entry: "new.dff", bytes: 1 }, EntryFile { entry: "NEW.dff", bytes: 1 }];
    let refused = plan_edits(&source, &twice).expect_err("one entry twice").to_string();
    assert!(refused.contains("twice"), "{refused}");
    fs::remove_dir_all(&root).fixture("clean up");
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
        raw.get_mut(..name.len())
            .fixture("a sample name fits the name field")
            .copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&raw);
    };
    entry(1, 1, "alpha.dff");
    entry(SECOND_SECTOR, SAMPLE_SECTORS, "beta.txd");
    bytes.resize(SAMPLE_ARCHIVE_BYTES, 0);
    bytes
        .get_mut(FIRST_SECTOR_START..FIRST_SECTOR_START + SAMPLE_PAYLOAD_BYTES)
        .fixture("the sample archive holds the first sector")
        .copy_from_slice(b"alpha-data");
    bytes
        .get_mut(SECOND_SECTOR_START..SECOND_SECTOR_START + SAMPLE_PAYLOAD_BYTES)
        .fixture("the sample archive holds the second sector")
        .copy_from_slice(b"beta-data!");
    return bytes;
}
