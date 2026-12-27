use super::*;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

const SECTOR_BYTES: usize = 2048;

/// A San Andreas archive with two entries of one sector.
fn sample_archive() -> Vec<u8>
{
    const NAME_BYTES: usize = 24;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VER2");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    for (first_sector, name) in [(1u32, "A.txt"), (2, "B.txt")]
    {
        let mut name = name.as_bytes().to_vec();
        name.resize(NAME_BYTES, 0);
        bytes.extend_from_slice(&first_sector.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&name);
    }
    for payload in [b"AAAA", b"BBBB"]
    {
        bytes.resize(bytes.len().next_multiple_of(SECTOR_BYTES), 0);
        bytes.extend_from_slice(payload);
    }
    bytes.resize(bytes.len().next_multiple_of(SECTOR_BYTES), 0);
    return bytes;
}

fn names(archive: &Path) -> Vec<String>
{
    let info = inspect_archive(archive, None, usize::MAX, None).expect("inspect the archive");
    assert_eq!(info.problems, Vec::<String>::new());
    return info.sample.into_iter().map(|entry| return entry.name).collect();
}

#[test]
fn an_archive_is_listed_verified_and_read()
{
    let folder = test_fixture_root("archive-contents-read");
    let source = folder.join("gta3.img");
    fs::write(&source, sample_archive()).expect("write the archive");

    let info = inspect_archive(&source, None, 10, Some("a.TXT")).expect("inspect the archive");
    assert_eq!((info.entries, info.matched, info.listed), (2, 1, 1));
    assert_eq!(info.total_entry_bytes, 2 * SECTOR_BYTES as u64);
    let expected = ArchiveEntry {
        name: "A.txt".to_string(),
        offset: SECTOR_BYTES as u64,
        bytes: SECTOR_BYTES as u64,
        packed: false,
    };
    assert_eq!(info.sample, [expected]);

    let verified = verify_archive(&source, None).expect("verify the archive");
    assert!(verified.valid, "{:?}", verified.problems);

    let output = folder.join("A.bin");
    let extracted = extract_archive_entry(&source, None, "a.txt", &output).expect("extract the entry");
    assert_eq!(extracted.bytes, SECTOR_BYTES as u64);
    let bytes = fs::read(&output).expect("read the extracted file");
    assert_eq!((bytes.len(), bytes.get(..4)), (SECTOR_BYTES, Some(b"AAAA".as_slice())));

    let missing = folder.join("missing.bin");
    let refused = extract_archive_entry(&source, None, "C.txt", &missing).expect_err("no such entry");
    assert!(refused.to_string().contains("C.txt"), "{refused}");
    assert!(!missing.exists());
    remove_fixture_tree(&folder);
}

#[test]
fn a_changed_copy_leaves_the_archive_alone()
{
    let folder = test_fixture_root("archive-contents-write");
    let source = folder.join("gta3.img");
    fs::write(&source, sample_archive()).expect("write the archive");
    let payload = folder.join("payload.bin");
    fs::write(&payload, b"NEW").expect("write the payload");

    let replaced = folder.join("replaced.img");
    let written = replace_archive_entry(&source, None, "a.txt", &payload, &replaced).expect("replace");
    assert!(written.replaced);
    assert_eq!((written.entries, written.payload_bytes), (2, 3));
    assert_eq!(names(&replaced), ["A.txt", "B.txt"]);
    let bytes = fs::read(&replaced).expect("read the copy");
    assert!(bytes.windows(3).any(|window| return window == b"NEW"));
    assert!(!bytes.windows(4).any(|window| return window == b"AAAA"));

    let added = folder.join("added.img");
    let written = replace_archive_entry(&source, None, "C.txt", &payload, &added).expect("add");
    assert!(!written.replaced);
    assert_eq!(names(&added), ["A.txt", "B.txt", "C.txt"]);

    let removed = folder.join("removed.img");
    let removal = remove_archive_entry(&source, None, "B.txt", &removed).expect("remove");
    assert_eq!(removal.entries, 1);
    assert_eq!(names(&removed), ["A.txt"]);

    // Neither the archive nor a file that is already there is written over.
    for output in [&source, &replaced]
    {
        assert!(remove_archive_entry(&source, None, "B.txt", output).is_err());
    }
    assert_eq!(fs::read(&source).expect("read the archive"), sample_archive());
    remove_fixture_tree(&folder);
}

#[test]
fn a_damaged_archive_is_told_and_not_carried_on()
{
    let folder = test_fixture_root("archive-contents-damaged");
    let source = folder.join("gta3.img");
    let whole = sample_archive();
    let cut = whole.get(..SECTOR_BYTES * 2).expect("the archive without its last entry");
    fs::write(&source, cut).expect("write the archive");

    let verified = verify_archive(&source, None).expect("verify the archive");
    assert!(!verified.valid);
    assert!(!verified.problems.is_empty());
    let output = folder.join("removed.img");
    assert!(remove_archive_entry(&source, None, "A.txt", &output).is_err());
    assert!(!output.exists());
    remove_fixture_tree(&folder);
}
