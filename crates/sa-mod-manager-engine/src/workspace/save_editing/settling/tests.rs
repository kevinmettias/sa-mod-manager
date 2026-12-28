//! What is written beside an edit, in saves of a game with its own codec and of
//! one that only a layout describes.

use crate::prelude::fs;
use crate::workspace::plugin_saves::{EditReport, edit_save, read_save, sample_save_for_editing};
use crate::workspace::save_editing::change_plan::Consent;
use crate::workspace::save_editing::edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};
use crate::workspace::save_editing::route::load_route;
use crate::workspace::save_write::OpenedSave;

const JUMP_TOTAL: &str = "stats.int[25]";
/// The same field as the game's own codec names it.
const JUMP_TOTAL_ADDRESS: &str = "stats.int.25";

fn owned(edits: &[(&str, &str)]) -> Vec<(String, String)>
{
    return edits.iter().map(|(address, value)| return ((*address).to_string(), (*value).to_string())).collect();
}

/// Edit a small San Andreas save after `before`, and return what was written. Of
/// its two stunt jumps the first is done, and its total says none is.
fn edited(name: &str, before: &[(&str, &str)], edits: &[(&str, &str)]) -> EditReport
{
    let root = std::env::temp_dir().join(format!("sa-mod-manager-settling-{name}-{}", std::process::id()));
    fs::create_dir_all(&root).expect("create fixture root");
    let source = root.join("GTASAsf1.b");
    fs::write(&source, sample_save_for_editing()).expect("write the sample");
    let backups = root.join("backups");
    let mut report = None;
    for edits in [before, edits].into_iter().filter(|edits| return !edits.is_empty())
    {
        let save = read_save(&source, None).expect("read the save");
        // A total that is typed alone leaves a save that contradicts itself.
        let consent = Consent::to([JUMP_TOTAL_ADDRESS.to_string()]);
        let options = LayoutPatchOptions { backup_dir: Some(backups.clone()), consent, ..LayoutPatchOptions::default() };
        let written = edit_save(&save.codec, save.opened(&source), &owned(edits), &options);
        report = Some(written.unwrap_or_else(|error| panic!("{edits:?}: {error}")));
    }
    fs::remove_dir_all(&root).expect("remove the fixture");
    return report.expect("something was edited");
}

/// The last value written at `address`.
fn written<'r>(report: &'r EditReport, address: &str) -> Option<&'r str>
{
    return report.changes.iter().rev().find(|change| return change.address == address).map(|change| return change.new.as_str());
}

#[test]
fn the_total_follows_the_items_whichever_way_they_were_edited()
{
    // The total was worked out while the first jump was still open.
    let report = edited("typed-total", &[], &[("stats.int.25", "1"), ("stunt_jump.1.completed", "true")]);
    assert_eq!(written(&report, JUMP_TOTAL), Some("2"));
    assert!(report.notes.iter().any(|note| return note.contains("set to 2 and not to 1")), "{:?}", report.notes);
    // Fewer than were counted: the total stops at none.
    let report = edited("low-total", &[], &[("stunt_jump.0.completed", "false")]);
    assert_eq!(written(&report, "stunt_jump.0.completed"), Some("false"));
    assert_eq!(written(&report, JUMP_TOTAL), None, "it was at none already");
    // Edited alone it stays as typed.
    let report = edited("total-alone", &[("stunt_jump.1.completed", "true")], &[("stats.int.25", "1")]);
    assert_eq!(written(&report, JUMP_TOTAL), None);
    assert!(report.notes.iter().any(|note| return note.contains("it is 1 now, and 2 of them are done")), "{:?}", report.notes);
}

#[test]
fn an_item_without_its_other_fields_does_not_hold_the_others_up()
{
    // This small save has no numbers of the script.
    let edits = [("stats.int.133", "100"), ("stats.int.134", "100"), ("stunt_jump.1.completed", "true")];
    let report = edited("one-fails", &[], &edits);
    assert_eq!(written(&report, JUMP_TOTAL), Some("2"));
    let told: Vec<&String> = report.notes.iter().filter(|note| return note.contains("only the field itself was changed")).collect();
    assert_eq!(told.len(), 2, "one for each: {told:?}");
    assert!(told.iter().any(|note| return note.contains("Michelle")) && told.iter().any(|note| return note.contains("Helena")));
}

#[test]
fn a_total_follows_the_items_of_a_save_that_only_a_layout_describes()
{
    let root = crate::test_support::repository_root();
    let path = root.join("packages").join("saints-row-2").join("fixtures").join("sample.bbsave");
    let mut bytes = fs::read(&path).expect("read the fixture");
    let route = load_route(&path, &bytes, None).expect("the package is there").expect("its layout fits");
    let fields = route.interpret(&bytes).expect("interpret the fixture").fields;
    let field = |address: &str| return fields.iter().find(|field| return field.path == address).expect("a field of the layout");
    // The fixture names nothing in its records, so the first becomes a stunt jump
    // that is still to be done, by the hash of its name.
    let hash = field("triggers.records[0].name_hash").offset;
    bytes.get_mut(hash..hash + 8).expect("the first record").copy_from_slice(&0xF491_5DDF_u64.to_le_bytes());
    let _ = route.write_checksum(&mut bytes).expect("the layout has a checksum");
    let found: i64 = field("collectibles.stunt_jumps_found").shown().parse().expect("the total");
    let folder = std::env::temp_dir().join(format!("sa-mod-manager-settling-layout-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("create the folder");
    let path = folder.join("sample.bbsave");
    fs::write(&path, &bytes).expect("write the save");
    let report = edit_layout_save(&LayoutPatchRequest {
        opened: OpenedSave::file(&path, &bytes),
        route: &route,
        edits: &owned(&[("triggers.records[0].done", "1")]),
        marks: &[],
        options: LayoutPatchOptions { output: Some(folder.join("edited.bbsave")), ..LayoutPatchOptions::default() },
    })
    .expect("the record is edited");
    fs::remove_dir_all(&folder).expect("remove the folder");
    let totals: Vec<&str> = report
        .changes
        .iter()
        .filter(|change| return change.address == "collectibles.stunt_jumps_found")
        .map(|change| return change.new.as_str())
        .collect();
    assert_eq!(totals, [(found + 1).to_string()]);
}
