//! Replacing files of synthetic version 7 packages, reparsed by a reader of
//! the test's own.

use std::collections::BTreeMap;
use std::ffi::CStr;
use std::io::Cursor;

use sa_mod_manager_archive_plan::Replacement;

use super::*;

const FOLDER: u32 = 0x7FFF_FF00;
const OPEN: u32 = 0x4E45_504F;
/// Sizes whose top bits spell version 162, as a drawable's do.
const SYSTEM: u32 = 0xA000_1234;
const GRAPHICS: u32 = 0x2000_5678;

fn resource(version: u32, content: &[u8]) -> Vec<u8>
{
    let mut bytes = b"RSC7".to_vec();
    for field in [version, SYSTEM, GRAPHICS]
    {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(content);
    return bytes;
}

/// A file row: the name's place, the stored size, the block, then two fields.
fn file_row(name: u64, stored: u64, block: u64, second_half: [u32; 2]) -> [u32; 4]
{
    let packed = name | (stored << 16) | (block << 40);
    return [packed as u32, (packed >> 32) as u32, second_half[0], second_half[1]];
}

/// A package with files out of block order, a hole, and a folder:
///
/// - block 1: `zeta.txt`, 700 plain bytes in two blocks
/// - block 3: unused, holding leftover bytes
/// - block 4: `x64/model.ydr`, a resource in one block
/// - block 5: `alpha.meta`, stored compressed (20 bytes for 900)
fn package(encryption: u32) -> Vec<u8>
{
    let names = b"\0alpha.meta\0x64\0zeta.txt\0model.ydr\0";
    let model = resource(162, &[0x44; 300]);
    let rows: [[u32; 4]; 5] = [
        [0, FOLDER, 1, 3],
        file_row(1, 20, 5, [900, 0]),
        [12, FOLDER, 4, 1],
        file_row(16, 0, 1, [700, 0]),
        file_row(25, model.len() as u64, 4 | (1 << 23), [SYSTEM, GRAPHICS]),
    ];
    let mut bytes = b"7FPR".to_vec();
    for field in [rows.len() as u32, names.len() as u32, encryption]
    {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(rows.iter().flatten().flat_map(|field| return field.to_le_bytes()));
    bytes.extend(names);
    let mut place = |block: usize, content: &[u8]| {
        bytes.resize(block.saturating_mul(512), 0);
        bytes.extend(content);
    };
    place(1, &[0x11; 700]);
    place(3, &[0x99; 512]);
    place(4, &model);
    place(5, &[0x33; 20]);
    bytes.resize(6 * 512, 0);
    return bytes;
}

/// Overwrite one byte of a fixture.
fn put(bytes: &mut [u8], at: usize, value: u8)
{
    *bytes.get_mut(at).expect("the byte lies inside the fixture") = value;
}

fn reader(bytes: &[u8]) -> RangeReader<Cursor<Vec<u8>>>
{
    return RangeReader::new(Cursor::new(bytes.to_vec()), bytes.len() as u64);
}

fn replace(bytes: &[u8], entry: &str, payload: &[u8]) -> Result<Vec<u8>, String>
{
    let head = payload.get(..64).unwrap_or(payload);
    let replacement = Replacement { entry, length: payload.len() as u64, head };
    let plan = crate::plan_rage_package_replacement(&mut reader(bytes), &replacement)?;
    return plan.apply(bytes, payload);
}

/// Each file's row and stored bytes, read without the code under test.
fn contents(bytes: &[u8]) -> BTreeMap<String, ([u32; 2], Vec<u8>)>
{
    // The header, then the rows: four fields of four bytes each.
    let (header, rest) = bytes.split_first_chunk::<16>().expect("a header");
    let fields = |bytes: &[u8; 16]| -> [u32; 4] {
        let (fields, _) = bytes.as_chunks::<4>();
        return <[[u8; 4]; 4]>::try_from(fields).expect("four fields").map(u32::from_le_bytes);
    };
    let [_, row_count, _, _] = fields(header);
    let (rows, names) = rest
        .split_at_checked((row_count as usize).saturating_mul(16))
        .expect("the rows lie inside the package");
    let (rows, _) = rows.as_chunks::<16>();
    let row = |index: usize| return fields(rows.get(index).expect("a row of the table"));
    let name = |at: u32| {
        let rest = names.get(at as usize..).expect("a name lies inside the package");
        let name = CStr::from_bytes_until_nul(rest).expect("a name ends");
        return name.to_str().expect("a name is text").to_string();
    };
    let mut files = BTreeMap::new();
    let mut folders = vec![(0usize, String::new())];
    while let Some((folder, path)) = folders.pop()
    {
        let [_, _, first, count] = row(folder);
        for index in first..first.saturating_add(count)
        {
            let index = index as usize;
            let [low, high, third, fourth] = row(index);
            if high == FOLDER
            {
                folders.push((index, format!("{path}{}/", name(low))));
                continue;
            }
            let start = ((high >> 8 & 0x7F_FFFF) as usize).saturating_mul(512);
            let stored = ((low >> 16) | (high & 0xFF) << 16) as usize;
            let length = if stored == 0 { third as usize } else { stored };
            let content = bytes
                .get(start..start.saturating_add(length))
                .expect("the file lies inside the package");
            files.insert(format!("{path}{}", name(low & 0xFFFF)), ([third, fourth], content.to_vec()));
        }
    }
    return files;
}

#[test]
fn replacing_a_file_keeps_every_other_file_byte_for_byte()
{
    let original = package(OPEN);
    let before = contents(&original);
    assert_eq!(before.len(), 3, "{before:?}");
    // Smaller, equal and larger than what is stored; larger both within the
    // file's own blocks and past them.
    for (target, sizes) in [("zeta.txt", [1, 700, 5000]), ("alpha.meta", [1, 20, 4000]), ("zeta.txt", [1000, 1024, 1500])]
    {
        for size in sizes
        {
            let case = format!("{target}, {size} bytes");
            let payload = vec![0xAB; size];
            let updated = replace(&original, target, &payload).unwrap_or_else(|error| panic!("{case}: {error}"));
            let mut expected = before.clone();
            expected.insert(target.to_string(), ([size as u32, 0], payload));
            assert_eq!(contents(&updated), expected, "{case}");
            assert_eq!(updated.len() % 512, 0, "{case}: whole blocks");
            assert!(updated.len() >= original.len(), "{case}: a package never shrinks");
            let listing = crate::list_rage_package(&mut reader(&updated)).unwrap_or_else(|error| panic!("{case}: {error}"));
            assert!(listing.problems.is_empty(), "{case}: {:?}", listing.problems);
        }
    }
}

#[test]
fn files_replaced_in_one_plan_each_hold_their_own_bytes()
{
    let original = package(OPEN);
    // The first stays in its blocks, the second is moved behind the last, and
    // the last grows past the package's old end or is moved itself.
    for last in [100, 600, 4000]
    {
        for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]]
        {
            let case = format!("{last} bytes, order {order:?}");
            let files = [
                ("zeta.txt", vec![0xA1; 900]),
                ("x64/model.ydr", resource(162, &[0xA2; 3000])),
                ("Alpha.meta", vec![0xA3; last]),
            ];
            let files = order.map(|index| return files.get(index).expect("one of the three files"));
            let edits = files.map(|(entry, bytes)| {
                return EntryEdit { entry, length: bytes.len() as u64, head: bytes.get(..64).unwrap_or(bytes) };
            });
            let plan = crate::plan_rage_package_edits(&mut reader(&original), &edits)
                .unwrap_or_else(|error| panic!("{case}: {error}"));
            let updated = plan
                .apply(&original, &files.map(|(_, bytes)| return bytes.as_slice()))
                .unwrap_or_else(|error| panic!("{case}: {error}"));
            let mut expected = contents(&original);
            for (entry, bytes) in files
            {
                let sizes = if entry.ends_with(".ydr") { [SYSTEM, GRAPHICS] } else { [bytes.len() as u32, 0] };
                expected.insert(entry.to_ascii_lowercase(), (sizes, bytes.clone()));
            }
            assert_eq!(contents(&updated), expected, "{case}");
            assert_eq!(updated.len() % 512, 0, "{case}: whole blocks");
            let listing = crate::list_rage_package(&mut reader(&updated)).unwrap_or_else(|error| panic!("{case}: {error}"));
            assert!(listing.problems.is_empty(), "{case}: {:?}", listing.problems);
        }
    }
    let twice = ["zeta.txt", "ZETA.txt"].map(|entry| return EntryEdit { entry, length: 1, head: b"n" });
    let refused = crate::plan_rage_package_edits(&mut reader(&original), &twice).expect_err("one file twice");
    assert!(refused.contains("twice"), "{refused}");
}

#[test]
fn a_replaced_resource_takes_its_sizes_from_the_new_header()
{
    let original = package(OPEN);
    for size in [0, 300, 3000]
    {
        let payload = resource(162, &vec![0xAB; size]);
        let updated = replace(&original, "X64/Model.ydr", &payload).expect("replace the resource");
        let mut expected = contents(&original);
        expected.insert("x64/model.ydr".to_string(), ([SYSTEM, GRAPHICS], payload));
        assert_eq!(contents(&updated), expected, "{size} bytes after the header");
        let row_of_model = 16 + 4 * 16;
        let marks = updated.get(row_of_model + 7).map(|byte| return byte & 0x80);
        assert_eq!(marks, Some(0x80), "the row still marks a resource");
    }
}

#[test]
fn a_larger_file_leaves_every_other_file_where_it_was()
{
    let original = package(OPEN);
    let updated = replace(&original, "zeta.txt", &[0xAB; 5000]).expect("replace");
    let table_end = 512;
    let stored = original.get(table_end..).expect("data behind the table");
    assert_eq!(
        updated.get(table_end..original.len()),
        Some(stored),
        "the data already stored is untouched, the new file follows it"
    );
}

#[test]
fn packages_and_payloads_that_cannot_be_written_correctly_are_refused_with_the_reason()
{
    let plain = |entry: &str, payload: &[u8]| {
        return replace(&package(OPEN), entry, payload).expect_err("the replacement is refused");
    };
    assert!(plain("missing.txt", b"new").contains("no file `missing.txt`"));
    assert!(plain("zeta.txt", b"").contains("empty file"));
    assert!(plain("x64/model.ydr", b"not a resource").contains("no RSC7 header"));
    assert!(plain("zeta.txt", &resource(162, b"")).contains("is not a resource"));
    assert!(plain("x64/model.ydr", &resource(7, b"")).contains("damaged RSC7 header"));
    let inside = plain("alpha.meta/inner.txt", b"new");
    assert!(inside.contains("a package within this one"), "{inside}");
    for encryption in [0x0FFF_FFF9, 0x0FEF_FFFF]
    {
        let error = replace(&package(encryption), "zeta.txt", b"new").expect_err("an encrypted table");
        assert!(error.contains("encrypted"), "{error}");
    }
    let unknown = replace(&package(5), "zeta.txt", b"new").expect_err("an unknown encryption");
    assert!(unknown.contains("unknown encryption"), "{unknown}");
}

#[test]
fn a_damaged_table_is_refused()
{
    let refusal = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = package(0);
        change(&mut bytes);
        return replace(&bytes, "zeta.txt", b"new").expect_err("the package is refused");
    };
    let row = |index: usize| return 16 + index * 16;
    let itself = refusal(&|bytes| put(bytes, row(2) + 8, 0));
    assert!(itself.contains("claim one row"), "{itself}");
    let orphan = refusal(&|bytes| put(bytes, row(2) + 12, 0));
    assert!(orphan.contains("belong to no folder"), "{orphan}");
    let past = refusal(&|bytes| put(bytes, row(1) + 5, 0x40));
    assert!(past.contains("outside the RPF package"), "{past}");
    let shared = refusal(&|bytes| put(bytes, row(1) + 5, 2));
    assert!(shared.contains("share stored bytes"), "{shared}");
}

#[test]
fn an_oversized_resource_is_listed_with_the_size_its_header_keeps()
{
    let length: u32 = 0x0100_0203;
    let names = b"\0big.ytd\0";
    let mut bytes = b"7FPR".to_vec();
    for field in [2, names.len() as u32, OPEN]
    {
        bytes.extend(field.to_le_bytes());
    }
    for field in [0, FOLDER, 1, 1].into_iter().chain(file_row(1, 0xFF_FFFF, 1 | (1 << 23), [SYSTEM, GRAPHICS]))
    {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(names);
    bytes.resize(512 + (length as usize).next_multiple_of(512), 0);
    let [low, second, third, high] = length.to_le_bytes();
    put(&mut bytes, 512 + 7, low);
    put(&mut bytes, 512 + 14, second);
    put(&mut bytes, 512 + 5, third);
    put(&mut bytes, 512 + 2, high);
    let listing = crate::list_rage_package(&mut reader(&bytes)).expect("list the package");
    assert_eq!(listing.find("BIG.ytd").map(|entry| return entry.length), Some(u64::from(length)));
}
