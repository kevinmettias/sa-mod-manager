//! Replacing entries of synthetic version 4 and version 6 packfiles, reparsed
//! with the index parsers the texture and navpoint codecs use.

use std::collections::BTreeMap;
use std::io::Cursor;

use super::*;
use crate::saints_row_2::parse_vpp_index;
use crate::saints_row_3::parse_vpp6_index;

const BLOCK: usize = 0x800;
/// A payload longer than one block, so every later entry must move.
const LARGER_BYTES: usize = 5000;

/// The runtime values version 4 archives carry in otherwise unused header bytes.
const UNUSED_HEADER_BYTES: [u8; 4] = [0xDE, 0xAD, 0xBE, 0xEF];

fn put(bytes: &mut [u8], offset: usize, value: usize)
{
    let value = u32::try_from(value).expect("a fixture value fits the field");
    put_bytes(bytes, offset, value.to_le_bytes());
}

fn put_bytes(bytes: &mut [u8], offset: usize, value: [u8; 4])
{
    *bytes
        .get_mut(offset..)
        .and_then(|rest| return rest.first_chunk_mut())
        .expect("the field lies inside the fixture") = value;
}

fn pad(bytes: &mut Vec<u8>)
{
    bytes.resize(bytes.len().next_multiple_of(BLOCK), 0);
}

/// A packfile written the way the games' archives are, without the code under
/// test.
pub(crate) fn packfile(version: usize, files: &[(&str, &str, &[u8])]) -> Vec<u8>
{
    let mut names = Vec::new();
    let mut extensions = Vec::new();
    let mut table = Vec::new();
    let mut data = Vec::new();
    let mut data_size = 0;
    for (stem, extension, content) in files
    {
        pad(&mut data);
        let mut row = vec![0u8; if version == 4 { 28 } else { 24 }];
        put(&mut row, 0, names.len());
        if version == 4
        {
            put(&mut row, 4, extensions.len());
            put(&mut row, 12, data.len());
            put(&mut row, 16, content.len());
            put_bytes(&mut row, 20, [0xFF; 4]);
            names.extend(format!("{stem}\0").bytes());
            extensions.extend(format!("{extension}\0").bytes());
        }
        else
        {
            put(&mut row, 8, data.len());
            put(&mut row, 12, content.len());
            put_bytes(&mut row, 16, [0xFF; 4]);
            names.extend(format!("{stem}.{extension}\0").bytes());
        }
        table.extend(row);
        data.extend(*content);
        data_size = data.len();
    }
    let mut bytes = vec![0u8; BLOCK];
    put(&mut bytes, 0, 0x5189_0ACE);
    put(&mut bytes, 4, version);
    put(&mut bytes, 0x154, files.len());
    put(&mut bytes, 0x15C, table.len());
    put(&mut bytes, 0x160, names.len());
    if version == 4
    {
        put(&mut bytes, 0x164, extensions.len());
        put(&mut bytes, 0x168, data_size);
        put_bytes(&mut bytes, 0x16C, [0xFF; 4]);
        put_bytes(&mut bytes, 0x170, UNUSED_HEADER_BYTES);
        pad(&mut data);
    }
    else
    {
        put(&mut bytes, 0x164, data_size);
        put_bytes(&mut bytes, 0x168, [0xFF; 4]);
    }
    bytes.extend(table);
    pad(&mut bytes);
    bytes.extend(names);
    pad(&mut bytes);
    if version == 4
    {
        bytes.extend(extensions);
        pad(&mut bytes);
    }
    bytes.extend(data);
    let file_size = bytes.len();
    put(&mut bytes, 0x158, file_size);
    return bytes;
}

fn reader(bytes: &[u8]) -> RangeReader<Cursor<Vec<u8>>>
{
    return RangeReader::new(Cursor::new(bytes.to_vec()), bytes.len() as u64);
}

fn replace(bytes: &[u8], entry: &str, payload: &[u8]) -> Result<Vec<u8>, String>
{
    let replacement = Replacement { entry, length: payload.len() as u64, head: &[] };
    let plan = plan_packfile_replacement(&mut reader(bytes), &replacement)?;
    return plan.apply(bytes, payload);
}

/// Every entry's bytes, read with the independent parser of the version.
fn contents(version: usize, bytes: &[u8]) -> BTreeMap<String, Vec<u8>>
{
    let length = bytes.len() as u64;
    let read = |offset: u64, length: u64| {
        let start = usize::try_from(offset).map_err(|error| return error.to_string())?;
        let length = usize::try_from(length).map_err(|error| return error.to_string())?;
        let end = start.saturating_add(length);
        return bytes
            .get(start..end)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| return format!("{start}..{end} is past the end"));
    };
    let index = if version == 4 { parse_vpp_index(length, read) } else { parse_vpp6_index(length, read) }
        .expect("the archive parses");
    return index
        .into_iter()
        .map(|(name, (offset, length))| {
            let start = usize::try_from(offset).expect("offset");
            let end = start.saturating_add(usize::try_from(length).expect("length"));
            return (name, bytes.get(start..end).expect("the entry lies inside the archive").to_vec());
        })
        .collect();
}

fn sample(version: usize) -> Vec<u8>
{
    return packfile(
        version,
        &[
            ("first", "xtbl", &[0x11; 3000]),
            ("Second", "peg_pc", &[0x22; 2048]),
            ("empty", "txt", &[]),
            ("last", "cts", &[0x33; 700]),
        ],
    );
}

#[test]
fn replacing_an_entry_keeps_every_other_entry_byte_for_byte()
{
    for version in [4, 6]
    {
        let original = sample(version);
        let before = contents(version, &original);
        for target in ["first.xtbl", "second.peg_pc", "last.cts"]
        {
            let present = before.get(target).expect("the fixture holds the target").len();
            for size in [1, present, LARGER_BYTES]
            {
                let case = format!("version {version}, {target}, {size} bytes");
                let payload = vec![0xAB; size];
                let updated = replace(&original, target, &payload)
                    .unwrap_or_else(|error| panic!("{case}: {error}"));
                let mut expected = before.clone();
                expected.insert(target.to_string(), payload);
                assert_eq!(contents(version, &updated), expected, "{case}");
                let again = list_packfile(&mut reader(&updated))
                    .unwrap_or_else(|error| panic!("{case}: {error}"));
                assert!(again.problems.is_empty(), "{case}: {:?}", again.problems);
                assert_eq!(again.entries.len(), before.len(), "{case}");
            }
        }
    }
}

#[test]
fn entries_replaced_in_one_plan_are_the_archive_one_replacement_after_another_makes()
{
    for version in [4, 6]
    {
        let original = sample(version);
        for sizes in [[1, LARGER_BYTES, 10], [LARGER_BYTES, 2048, LARGER_BYTES], [3000, 1, 2048]]
        {
            for targets in [["first.xtbl", "Second.peg_pc", "last.cts"], ["last.cts", "empty.txt", "FIRST.xtbl"]]
            {
                let case = format!("version {version}, {targets:?}, {sizes:?} bytes");
                let payloads = [vec![0xA1; sizes[0]], vec![0xA2; sizes[1]], vec![0xA3; sizes[2]]];
                let mut one_by_one = original.clone();
                for (target, payload) in targets.iter().zip(&payloads)
                {
                    one_by_one = replace(&one_by_one, target, payload).unwrap_or_else(|error| panic!("{case}: {error}"));
                }
                let edits: Vec<EntryEdit<'_>> = targets
                    .iter()
                    .zip(&payloads)
                    .map(|(entry, payload)| return EntryEdit { entry, length: payload.len() as u64, head: &[] })
                    .collect();
                let updated = plan_packfile_edits(&mut reader(&original), &edits)
                    .and_then(|plan| return plan.apply(&original, &payloads.each_ref().map(|bytes| return bytes.as_slice())))
                    .unwrap_or_else(|error| panic!("{case}: {error}"));
                assert!(updated == one_by_one, "{case}");
            }
        }
        let twice = ["first.xtbl", "FIRST.xtbl"].map(|entry| return EntryEdit { entry, length: 1, head: &[] });
        let refused = plan_packfile_edits(&mut reader(&original), &twice).expect_err("one entry twice");
        assert!(refused.contains("twice"), "{refused}");
    }
}

#[test]
fn replacing_an_entry_with_its_own_bytes_gives_the_same_archive()
{
    for version in [4, 6]
    {
        let original = sample(version);
        for target in ["first.xtbl", "Second.peg_pc", "last.cts"]
        {
            let payload = contents(version, &original)
                .remove(&target.to_ascii_lowercase())
                .expect("the fixture holds the target");
            let updated = replace(&original, target, &payload).expect("replace");
            assert_eq!(updated, original, "version {version}, {target}");
        }
    }
}

#[test]
fn a_replaced_archive_keeps_the_unused_header_bytes_and_its_padding_rule()
{
    let updated = replace(&sample(4), "last.cts", &[0xAB; 10]).expect("replace version 4");
    assert_eq!(updated.get(0x170..0x174), Some(UNUSED_HEADER_BYTES.as_slice()));
    assert_eq!(updated.len() % BLOCK, 0, "version 4 pads its last entry");
    let updated = replace(&sample(6), "last.cts", &[0xAB; 10]).expect("replace version 6");
    assert_eq!(updated.len() % BLOCK, 10, "version 6 ends at its last entry");
}

#[test]
fn archives_that_cannot_be_written_correctly_are_refused_with_the_reason()
{
    let refusal = |change: &dyn Fn(&mut Vec<u8>), version: usize| {
        let mut bytes = sample(version);
        change(&mut bytes);
        let error = replace(&bytes, "first.xtbl", b"new").expect_err("the archive is refused");
        assert!(list_packfile(&mut reader(&bytes)).is_err(), "it does not verify either: {error}");
        return error;
    };
    for version in [4, 6]
    {
        let compressed = refusal(&|bytes| put(bytes, 0x14C, 0x4801), version);
        assert!(compressed.contains("is compressed"), "{compressed}");
        let condensed = refusal(&|bytes| put(bytes, 0x14C, 0x2), version);
        assert!(condensed.contains("condensed"), "{condensed}");
        let unknown = refusal(&|bytes| put(bytes, 0x14C, 0x10), version);
        assert!(unknown.contains("unknown header flags"), "{unknown}");
        let compressed_at = if version == 4 { 20 } else { 16 };
        let entry = refusal(&|bytes| put(bytes, BLOCK + compressed_at, 99), version);
        assert!(entry.contains("`first.xtbl` is compressed"), "{entry}");
        let truncated = refusal(&|bytes| bytes.truncate(bytes.len() - 1), version);
        assert!(truncated.contains("records"), "{truncated}");
        let offset_at = if version == 4 { 28 + 12 } else { 24 + 8 };
        let moved = refusal(&|bytes| put(bytes, BLOCK + offset_at, 0x10), version);
        assert!(moved.contains("not packed in table order"), "{moved}");
        let other_version = refusal(&|bytes| put(bytes, 4, 10), version);
        assert!(other_version.contains("version 10"), "{other_version}");
    }
}

#[test]
fn a_missing_entry_and_an_empty_payload_are_refused()
{
    let missing = replace(&sample(6), "absent.txt", b"new").expect_err("no such entry");
    assert!(missing.contains("no entry named `absent.txt`"), "{missing}");
    let empty = replace(&sample(6), "first.xtbl", b"").expect_err("nothing to store");
    assert!(empty.contains("empty file"), "{empty}");
}

#[test]
fn two_entries_under_one_name_are_a_problem()
{
    let bytes = packfile(6, &[("same", "txt", b"one"), ("SAME", "txt", b"two")]);
    let listing = list_packfile(&mut reader(&bytes)).expect("the layout is sound");
    assert!(!listing.problems.is_empty());
    let error = replace(&bytes, "same.txt", b"new").expect_err("which one is meant is unknown");
    assert!(error.contains("damaged"), "{error}");
}
