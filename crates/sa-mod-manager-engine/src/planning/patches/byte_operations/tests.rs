use super::{ByteEdit, apply_byte_patches, byte_patches_between};
use crate::planning::patches::{LinePatch, parse_profile_patches};
use std::collections::BTreeMap;

fn patches(operations: &[serde_json::Value]) -> Result<Vec<LinePatch>, String>
{
    let extra = BTreeMap::from([("patches".to_string(), serde_json::json!({ "game.exe": operations }))]);
    let mut read = parse_profile_patches(&extra).map_err(|why| return why.to_string())?;
    return Ok(read.remove("game.exe").unwrap_or_default());
}

fn edit(found: &str, with: &str) -> serde_json::Value
{
    return serde_json::json!({ "op": "replace-bytes", "match": found, "with": with });
}

#[test]
fn bytes_are_replaced_at_the_one_place_that_has_them()
{
    let read = patches(&[edit("22 ?? 44", "?? 90 91")]).expect("an edit");
    let done = apply_byte_patches(&[0x11, 0x22, 0x33, 0x44, 0x55], &read);
    assert_eq!(done.bytes, [0x11, 0x22, 0x90, 0x91, 0x55]);
    assert_eq!((done.applied, done.unmatched.len()), (1, 0));
    assert_eq!(done.edits, [ByteEdit { at: 1, before: "22 33 44".to_string(), after: "22 90 91".to_string() }]);
}

#[test]
fn an_edit_without_a_sure_place_is_left_out_and_told()
{
    let read = patches(&[edit("22", "90"), edit("77 88", "90 90")]).expect("edits");
    let done = apply_byte_patches(&[0x22, 0x11, 0x22], &read);
    assert_eq!(done.bytes, [0x22, 0x11, 0x22]);
    assert_eq!(done.applied, 0);
    assert!(done.unmatched[0].contains("several places") && done.unmatched[1].contains("does not have"), "{:?}", done.unmatched);
}

#[test]
fn a_place_decides_between_two_and_a_file_that_moved_is_still_found()
{
    let mut operation = edit("22 33", "90 91");
    operation["at"] = "3".into();
    let read = patches(&[operation]).expect("an edit");
    assert_eq!(apply_byte_patches(&[0x22, 0x33, 0, 0x22, 0x33], &read).bytes, [0x22, 0x33, 0, 0x90, 0x91]);
    assert_eq!(apply_byte_patches(&[0, 0x22, 0x33, 0, 0], &read).bytes, [0, 0x90, 0x91, 0, 0], "another version of the file");
    let again = apply_byte_patches(&[0, 0, 0, 0x90, 0x91], &read);
    assert_eq!((again.applied, again.edits.len(), again.unmatched.len()), (1, 0, 0), "it was done before");
}

#[test]
fn what_cannot_be_an_edit_is_refused_when_the_profile_is_read()
{
    for (found, with) in [("", ""), ("22 33", "90"), ("2G", "90"), ("22", "")]
    {
        assert!(patches(&[edit(found, with)]).is_err(), "{found} {with}");
    }
    assert!(patches(&[serde_json::json!({ "op": "replace-bytes", "match": "22" })]).is_err());
    assert!(patches(&[serde_json::json!({ "op": "replace-bytes", "match": "22", "with": "23", "at": "zz" })]).is_err());
}

#[test]
fn the_difference_of_two_files_becomes_edits_that_make_the_one_from_the_other()
{
    let before: Vec<u8> = (0..=255).cycle().take(4000).collect();
    let mut after = before.clone();
    for (at, byte) in [(0, 9), (700, 1), (703, 2), (3999, 7)]
    {
        after[at] = byte;
    }
    let operations = byte_patches_between(&before, &after).expect("a few edits");
    assert_eq!(operations.len(), 3, "two of them are close: {operations:?}");
    let done = apply_byte_patches(&before, &patches(&operations).expect("edits"));
    assert_eq!((done.bytes == after, done.applied, done.unmatched.len()), (true, 3, 0));
    assert!(byte_patches_between(&before, &after[1..]).is_err(), "another length");
    let other: Vec<u8> = (0..200_000).map(|_| return 0).collect();
    assert!(byte_patches_between(&other, &vec![1; 200_000]).is_err(), "another file");
    assert_eq!(byte_patches_between(&before, &before), Ok(Vec::new()));
}
