//! Tests that a permanent install deploys the way the game's package chose.

use crate::planning::rollback_journal;
use crate::prelude::*;
use crate::test_support::{
    ArchiveGame, COPIES_AND_LISTS, LEAVES_SLOT_OUT, LINKABLE_BYTES, PUTS_SLOT_IN_PACK, SLOT_FILE, StubStrategy, pack,
};

const NEW_SLOT: &[u8; 16] = b"the mod's bytes!";

#[test]
fn an_install_puts_a_mod_file_into_the_archive_its_strategy_names()
{
    let game = ArchiveGame::install("install-into-archive", PUTS_SLOT_IN_PACK);
    let original = game.pack_bytes();

    game.apply_install(&[(SLOT_FILE, NEW_SLOT), ("readme.txt", b"notes")]).fixture("install");

    assert_eq!(game.pack_bytes(), pack(NEW_SLOT), "only the one entry changes");
    assert!(!game.root.join("data").join(SLOT_FILE).exists(), "the file is inside the archive instead");
    assert_eq!(fs::read(game.root.join("data").join("readme.txt")).fixture("read the copied file"), b"notes");
    assert_eq!(game.leftovers(&game.root), Vec::<PathBuf>::new());

    let (journal, _) = game.only_journal();
    rollback_journal(&journal, &game.root).fixture("undo the install");
    assert_eq!(game.pack_bytes(), original, "undoing the install restores the archive");
    assert!(!game.root.join("data").join("readme.txt").exists());
    game.remove();
}

#[test]
fn an_archive_the_package_itself_brings_is_edited_after_it_is_copied()
{
    // Copy workers met the two files in either order, so the edit could be
    // applied to the game's archive and then be lost under the copy.
    let game = ArchiveGame::install("install-brings-archive", PUTS_SLOT_IN_PACK);
    let brought =
        [b"archive from mod".as_slice(), b"first file bytes", b"replaced anyway!", b"last file's data"].concat();
    let mut files: Vec<(String, Vec<u8>)> =
        (0..24).map(|index| return (format!("extra/{index}.txt"), vec![index; 64])).collect();
    files.push(("pack.img".to_string(), brought.clone()));
    files.push((SLOT_FILE.to_string(), NEW_SLOT.to_vec()));
    let files: Vec<(&str, &[u8])> =
        files.iter().map(|(path, bytes)| return (path.as_str(), bytes.as_slice())).collect();

    game.apply_install(&files).fixture("install");

    let mut expected = brought;
    expected.splice(32..48, NEW_SLOT.iter().copied());
    assert_eq!(game.pack_bytes(), expected);
    game.remove();
}

#[test]
fn an_install_from_the_users_own_folder_shares_no_file_with_it()
{
    // A linked file changed with the user's folder, and the uninstall was then
    // refused as changed after the transaction.
    let game = ArchiveGame::install("install-links", StubStrategy::BuiltIn("link"));
    let model = vec![1u8; LINKABLE_BYTES];

    game.apply_install(&[("model.bin", &model)]).fixture("install");

    let source = game.root.join("..").join("package").join("payload").join("model.bin");
    fs::write(&source, b"after!").fixture("write into the package's file");
    let installed = fs::read(game.root.join("data").join("model.bin")).fixture("read the installed file");
    assert_eq!(installed, model);
    game.remove();
}

#[test]
fn an_install_leaves_out_what_the_strategy_leaves_out()
{
    let game = ArchiveGame::install("install-leaves-out", LEAVES_SLOT_OUT);

    game.apply_install(&[(SLOT_FILE, NEW_SLOT), ("kept.txt", b"kept")]).fixture("install");

    assert!(!game.root.join("data").join(SLOT_FILE).exists());
    assert!(game.root.join("data").join("kept.txt").is_file());
    let (_, journal) = game.only_journal();
    assert!(journal.contains("strategy_skip=slot.bin"), "{journal}");
    game.remove();
}

#[test]
fn an_install_is_refused_for_a_game_deployed_through_an_overlay()
{
    // It used to be copied into the game folder the overlay exists to protect.
    let game = ArchiveGame::install("install-overlay", StubStrategy::BuiltIn("overlay"));

    let error = game.apply_install(&[("model.dat", b"model")]).expect_err("an overlay has no permanent files");

    assert!(error.to_string().contains("overlay"), "{error}");
    assert!(!game.root.join("data").join("model.dat").exists());
    assert_eq!(game.journals(), Vec::<PathBuf>::new(), "nothing was started");
    game.remove();
}

/// A strategy that puts `slot.bin` into the archive with this plan.
fn with_plan(plan: &str) -> String
{
    return format!(r#"{{"action":"archive-replace","archive":"data/pack.img",{plan}}}"#);
}

/// A plan that holds these segments and is otherwise right.
fn with_segments(segments: &str) -> String
{
    return with_plan(&format!(
        r#""entry":"slot.bin","edits":[{{"entry":"slot.bin","replaced":true}}],"prefix_hex":"","segments":[{segments}]"#
    ));
}

/// Install `slot.bin` with this strategy, expect a refusal, and return it. The
/// archive must be as it was, with nothing beside it.
fn refused_install(name: &str, accepted: &str, refused: &str) -> String
{
    let game = ArchiveGame::install(name, StubStrategy::Plugin { needle: SLOT_FILE, accepted, refused });
    let original = game.pack_bytes();
    fs::write(game.root.join("data").join("pack.bin"), b"no archive").fixture("write a game file");
    let error = game.apply_install(&[(SLOT_FILE, NEW_SLOT)]).expect_err(accepted).to_string();
    assert_eq!(game.pack_bytes(), original, "{accepted}");
    assert_eq!(game.leftovers(&game.root), Vec::<PathBuf>::new(), "{accepted}");
    game.remove();
    return error;
}

#[test]
fn an_archive_plan_that_would_write_a_wrong_archive_is_refused()
{
    let head = r#"{"kind":"source","offset":0,"length":32}"#;
    let payload = r#"{"kind":"payload","edit":0,"offset":0,"length":16}"#;
    let tail = r#"{"kind":"source","offset":48,"length":16}"#;
    let right = format!("{head},{payload},{tail}");
    let cases = [
        // The first file would hold the last one's bytes.
        (
            with_segments(&format!(
                r#"{{"kind":"source","offset":0,"length":16}},{tail},{payload},{tail}"#
            )),
            "`first.bin` would change",
        ),
        (with_segments(r#"{"kind":"source","offset":0,"length":64}"#), "does not hold the new file"),
        (with_segments(&format!("{head},{payload}")), "outside the file"),
        (
            with_segments(&format!(r#"{head},{payload},{{"kind":"source","offset":60,"length":16}}"#)),
            "past the end of the archive",
        ),
        (
            with_segments(&format!(r#"{head},{{"kind":"payload","edit":0,"offset":8,"length":16}},{tail}"#)),
            "past the end of the new entry",
        ),
        (
            with_segments(&format!(r#"{head},{{"kind":"payload","edit":1,"offset":0,"length":16}},{tail}"#)),
            "an edit nobody asked for",
        ),
        (
            with_segments(&format!(r#"{right},{{"kind":"zero","length":1099511627776}}"#)),
            "at most",
        ),
        (with_segments(&format!(r#"{right},{{"kind":"invent","length":1}}"#)), "invalid plan"),
        (
            with_plan(r#""entry":"slot.bin","edits":[{"entry":"slot.bin","replaced":true}],"prefix_hex":"""#),
            "invalid plan",
        ),
        (
            with_plan(&format!(r#""entry":"slot.bin","edits":[],"prefix_hex":"","segments":[{right}]"#)),
            "0 entries were planned instead of 1",
        ),
        (
            with_plan(&format!(
                r#""entry":"slot.bin","edits":[{{"entry":"slot.bin","replaced":false}}],"prefix_hex":"","segments":[{right}]"#
            )),
            "whether `slot.bin` is new",
        ),
        (
            with_plan(r#""entry":"slot.bin","error":"its table of contents is encrypted""#),
            "its table of contents is encrypted",
        ),
    ];
    for (index, (answer, reason)) in cases.iter().enumerate()
    {
        let error = refused_install(&format!("install-bad-plan-{index}"), answer, COPIES_AND_LISTS);
        assert!(error.contains(reason), "{answer}: {error}");
    }
}

#[test]
fn an_archive_no_mod_may_change_is_refused()
{
    let edit_of = |archive: &str, entry: &str| {
        return format!(r#"{{"action":"archive-replace","archive":"{archive}","entry":"{entry}"}}"#);
    };
    let cases = [
        (edit_of("../other/pack.img", "slot.bin"), "unsafe"),
        (edit_of("C:/other/pack.img", "slot.bin"), "unsafe"),
        (edit_of(".sa-mod-manager/pack.img", "slot.bin"), "manager-state"),
        (edit_of("data/none.img", "slot.bin"), "no such archive"),
        (edit_of("archive-game.exe", "slot.bin"), "runtime-layer"),
        (edit_of("data/pack.bin", "slot.bin"), "archive_extensions"),
        (edit_of("data/pack.img", "../slot.bin"), "path inside the archive"),
        (edit_of("data/pack.img", "/slot.bin"), "path inside the archive"),
        (
            r#"{"action":"archive-replace","archive":"data/pack.img","entry":"slot.bin","payload":7}"#.to_string(),
            "is missing `payload`",
        ),
        (
            r#"{"action":"archive-replace","archive":"data/pack.img","entry":"slot.bin","payload":"none.bin"}"#
                .to_string(),
            "is not a file in the mod source",
        ),
    ];
    for (index, (answer, reason)) in cases.iter().enumerate()
    {
        let error = refused_install(&format!("install-bad-archive-{index}"), answer, COPIES_AND_LISTS);
        assert!(error.contains(reason), "{answer}: {error}");
    }
}

#[test]
fn an_archive_its_plugin_finds_damaged_is_not_rewritten()
{
    let StubStrategy::Plugin { accepted, .. } = PUTS_SLOT_IN_PACK else
    {
        unreachable!("the strategy is a plugin");
    };
    let damaged = r#"{"action":"copy","valid":false,"problems":["two files overlap"],"entries":[]}"#;
    let error = refused_install("install-damaged-archive", accepted, damaged);
    assert!(error.contains("two files overlap"), "{error}");
    let listed_outside = r#"{"action":"copy","valid":true,"problems":[],"entries":[
        {"name":"slot.bin","offset":60,"length":16}]}"#;
    let error = refused_install("install-listing-outside", accepted, listed_outside);
    assert!(error.contains("outside the file"), "{error}");
}
