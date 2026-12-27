use super::*;
use std::path::PathBuf;
use crate::edit_plan::{EditPlan, EditSegment, EntryFile, plan_edits, plan_without};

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
const SAMPLE_ENTRY_BYTES: u64 = 2 * SECTOR_BYTES;
const FIRST_SECTOR_START: usize = SECTOR_BYTES as usize;
const SECOND_SECTOR_START: usize = 2 * SECTOR_BYTES as usize;
const SAMPLE_ARCHIVE_BYTES: usize = SAMPLE_ARCHIVE_SECTORS * SECTOR_BYTES as usize;
/// Where the second directory entry, and its name field, start.
const SECOND_ENTRY_AT: usize = HEADER_BYTES + ENTRY_BYTES;
const SECOND_NAME_AT: usize = SECOND_ENTRY_AT + ENTRY_NAME_AT;

#[test]
fn verifies_structure_and_reports_every_problem()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-img-verify-{}",
        std::process::id()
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
        "sa-mod-manager-img-list-{}",
        std::process::id()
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

/// A folder for one test, removed when the test ends.
struct Folder(PathBuf);

impl Folder
{
    fn new(tag: &str) -> Self
    {
        let path = std::env::temp_dir().join(format!("sa-mod-manager-img-{tag}-{}", std::process::id()));
        fs::create_dir_all(&path).fixture("create the folder");
        return Self(path);
    }

    fn holding(&self, name: &str, bytes: &[u8]) -> PathBuf
    {
        let path = self.0.join(name);
        fs::write(&path, bytes).fixture("write the file");
        return path;
    }
}

impl Drop for Folder
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Carry a plan out the way the host does.
fn carried_out(plan: &EditPlan, source: &[u8], files: &[Vec<u8>]) -> Vec<u8>
{
    let mut bytes = plan.prefix.clone();
    for segment in &plan.segments
    {
        match *segment
        {
            EditSegment::Source { offset, length } =>
            {
                let range = offset as usize..offset.saturating_add(length) as usize;
                bytes.extend_from_slice(source.get(range).fixture("the segment lies in the source"));
            }
            EditSegment::File { file, .. } =>
            {
                bytes.extend_from_slice(files.get(file).fixture("the segment names an edited file"));
            }
            EditSegment::Zero { length } => bytes.resize(bytes.len().saturating_add(length as usize), 0),
        }
    }
    return bytes;
}

/// The name, size in sectors and stored bytes of every entry of an archive.
fn held(folder: &Folder, archive: &[u8]) -> Vec<(String, u16, Vec<u8>)>
{
    let path = folder.holding("listed.img", archive);
    let info = inspect_img_archive(&path, usize::MAX, None).fixture("inspect");
    assert_eq!(info.out_of_bounds, 0);
    return info
        .sample
        .iter()
        .map(|entry| {
            let start = u64::from(entry.offset_sectors).saturating_mul(SECTOR_BYTES) as usize;
            let end = start.saturating_add(entry.bytes as usize);
            assert_eq!(entry.archive_sectors, 0, "the size is in the field the game uses");
            let stored = archive.get(start..end).fixture("the entry lies in the archive").to_vec();
            return (entry.name.clone(), entry.streaming_sectors, stored);
        })
        .collect();
}

/// `bytes` with zeroes up to a whole number of sectors.
fn padded(bytes: &[u8]) -> Vec<u8>
{
    let mut padded = bytes.to_vec();
    padded.resize(bytes.len().div_ceil(SECTOR_BYTES as usize).saturating_mul(SECTOR_BYTES as usize), 0);
    return padded;
}

#[test]
fn a_replaced_entry_keeps_its_place_and_every_other_entry_its_bytes()
{
    let folder = Folder::new("replace");
    let original = sample_img();
    let source = folder.holding("gta3.img", &original);
    let alpha = original.get(FIRST_SECTOR_START..SECOND_SECTOR_START).fixture("the first entry").to_vec();
    let two_sectors = SAMPLE_ENTRY_BYTES as usize;

    // Smaller, equal and larger than the entry's two sectors.
    for (size, sectors) in [(700, 1), (two_sectors, SAMPLE_SECTORS), (two_sectors + 1, SAMPLE_SECTORS + 1)]
    {
        let files = [vec![0xA5u8; size]];
        let plan = plan_edits(&source, &[EntryFile { entry: "BETA.txd", bytes: size as u64 }]).fixture("plan");
        let derived = carried_out(&plan, &original, &files);
        let expected = vec![
            ("alpha.dff".to_string(), 1, alpha.clone()),
            ("beta.txd".to_string(), sectors, padded(&files[0])),
        ];
        assert_eq!(held(&folder, &derived), expected, "{size} bytes");
    }
    assert_eq!(fs::read(&source).fixture("read the source"), original);
}

#[test]
fn many_entries_are_written_in_one_plan()
{
    let folder = Folder::new("edits");
    let original = sample_img();
    let source = folder.holding("gta3.img", &original);
    let names = ["gamma.dff", "BETA.txd", "delta.dff", "alpha.dff"];
    let files = [vec![0x31; 3000], vec![0x32; SAMPLE_ENTRY_BYTES as usize + 1], vec![0x33; 10], vec![0x34; 5]];
    let asked_for: Vec<EntryFile<'_>> = names
        .iter()
        .zip(&files)
        .map(|(entry, bytes)| return EntryFile { entry, bytes: bytes.len() as u64 })
        .collect();
    let plan = plan_edits(&source, &asked_for).fixture("plan");
    let edited: Vec<(&str, bool)> =
        plan.edited.iter().map(|entry| return (entry.name.as_str(), entry.replaced)).collect();
    assert_eq!(edited, [("gamma.dff", false), ("beta.txd", true), ("delta.dff", false), ("alpha.dff", true)]);

    let [gamma, beta, delta, alpha] = &files;
    let expected = vec![
        ("alpha.dff".to_string(), 1, padded(alpha)),
        ("beta.txd".to_string(), 3, padded(beta)),
        ("gamma.dff".to_string(), 2, padded(gamma)),
        ("delta.dff".to_string(), 1, padded(delta)),
    ];
    assert_eq!(held(&folder, &carried_out(&plan, &original, &files)), expected);

    let twice = [EntryFile { entry: "new.dff", bytes: 1 }, EntryFile { entry: "NEW.dff", bytes: 1 }];
    let refused = plan_edits(&source, &twice).expect_err("one entry twice").to_string();
    assert!(refused.contains("twice"), "{refused}");
}

#[test]
fn an_archive_without_an_entry_keeps_the_others()
{
    let folder = Folder::new("remove");
    let original = sample_img();
    let source = folder.holding("gta3.img", &original);
    let alpha = original.get(FIRST_SECTOR_START..SECOND_SECTOR_START).fixture("the first entry").to_vec();
    let plan = plan_without(&source, "BETA.txd").fixture("plan");
    let derived = carried_out(&plan, &original, &[]);
    assert_eq!(held(&folder, &derived), vec![("alpha.dff".to_string(), 1, alpha)]);

    let refused = plan_without(&source, "gamma.dff").expect_err("no such entry").to_string();
    assert!(refused.contains("gamma.dff"), "{refused}");
}

#[test]
fn a_damaged_directory_is_refused_rather_than_carried_on()
{
    let folder = Folder::new("damaged");
    let mut bytes = sample_img();
    bytes
        .get_mut(HEADER_BYTES..HEADER_BYTES + U32_BYTES)
        .fixture("the first entry's offset field")
        .copy_from_slice(&u32::MAX.to_le_bytes());
    let source = folder.holding("gta3.img", &bytes);
    assert!(plan_edits(&source, &[EntryFile { entry: "alpha.dff", bytes: 1 }]).is_err());
    assert!(plan_without(&source, "beta.txd").is_err());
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
