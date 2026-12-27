//! Tests that an environment holds mod files the way the game's package deploys them, and never through a write to the install or the library.

use crate::model::CowEntryKind;
use crate::prelude::FixtureValue;
use crate::test_support::{
    ArchiveGame, LEAVES_SLOT_OUT, LINKABLE_BYTES, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE, StubStrategy, pack,
};
use super::*;

const NEW_SLOT: &[u8; 16] = b"the mod's bytes!";
const OLD_SLOT: &[u8; 16] = b"the game's bytes";

/// Large assets are linked instead of copied, as where the volume cannot clone.
const LINKING: CowBuildOptions =
    CowBuildOptions { hardlink: true, hash_links: false, clone: false, force: ForceMode::Unforced };

/// Nothing in the environment is shared (`--copy`).
const COPYING: CowBuildOptions =
    CowBuildOptions { hardlink: false, hash_links: false, clone: false, force: ForceMode::Unforced };

fn environment_file(game: &ArchiveGame, path: &str) -> PathBuf
{
    return environment_root(&game.root, "p").join(path);
}

fn recorded(game: &ArchiveGame) -> CowManifest
{
    return read_manifest(&game.root, "p").fixture("manifest").fixture("written manifest");
}

/// Why a refresh leaves the environment in need of a rebuild.
fn rebuild_reason(game: &ArchiveGame) -> Option<String>
{
    return refresh_environment_folder_loader(&game.root, "p").fixture("refresh").rebuild_reason;
}

/// The environment verifies in full, is current, and a refresh finds nothing
/// a build would do differently.
fn assert_sound(game: &ArchiveGame)
{
    let verified = verify_environment(&game.root, "p").fixture("verify");
    assert!(verified.ok, "{verified:?}");
    assert_eq!(verified.unexpected, Vec::<String>::new());
    assert!(!environment_status(&game.root, "p").fixture("status").stale);
    assert_eq!(rebuild_reason(game), None);
    let verified = verify_environment(&game.root, "p").fixture("verify the refreshed environment");
    assert!(verified.ok, "{verified:?}");
}

#[test]
fn an_archive_edit_changes_the_environments_archive_and_never_the_games()
{
    // With linked assets the environment's archive starts as the install's own
    // file under a second name: written into, the edit would reach the game.
    let game = ArchiveGame::install("environment-archive-edit", PUTS_SLOT_IN_PACK);
    let original = game.pack_path();
    let beside = game.root.join("data").join("other.img");
    fs::write(&beside, b"another archive").fixture("write a second archive");
    let mut permissions = fs::metadata(&original).fixture("read metadata").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&original, permissions).fixture("mark the archive read-only");
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT), ("readme.txt", b"notes")]);

    let report = build_environment_with_options(&game.root, "p", LINKING).fixture("build");

    assert_eq!(fs::read(environment_file(&game, PACK)).fixture("read"), pack(NEW_SLOT));
    assert_eq!(game.pack_bytes(), pack(OLD_SLOT), "the game's archive is untouched");
    let is_read_only = fs::metadata(&original).fixture("read metadata").permissions().readonly();
    assert!(is_read_only, "and so are its attributes");
    assert!(!environment_file(&game, "data/slot.bin").exists());
    assert_eq!(fs::read(environment_file(&game, "data/readme.txt")).fixture("read"), b"notes");
    assert_eq!(game.leftovers(&environment_root(&game.root, "p")), Vec::<PathBuf>::new());

    let manifest = recorded(&game);
    let kind_of = |path: &str| return manifest.base.iter().find(|entry| return entry.path == path).map(|entry| return entry.kind);
    assert_eq!(kind_of("data/other.img"), Some(CowEntryKind::Link), "this build links archives");
    assert_eq!(kind_of(PACK), None, "the edited archive is not the game's any more");
    assert!(!report.write_isolated, "the other archive is still shared");
    let edited = manifest.edited_archives.first().fixture("the edited archive is recorded");
    assert_eq!((edited.path.as_str(), edited.edits.len()), (PACK, 1));
    assert_eq!(edited.placed, None);
    assert_sound(&game);
    sa_mod_manager_file_system::clear_read_only(&original).fixture("let the fixture be removed");
    game.remove();
}

#[test]
fn an_archive_a_mod_brings_is_edited_without_changing_the_library()
{
    let game = ArchiveGame::install("environment-library-archive", PUTS_SLOT_IN_PACK);
    let brought = pack(b"the first bytes!");
    game.add_mod("base", &[("pack.img", &brought)]);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    game.add_mod("more", &[(SLOT_FILE, b"the last mod won")]);

    build_environment_with_options(&game.root, "p", LINKING).fixture("build");

    assert_eq!(fs::read(environment_file(&game, PACK)).fixture("read"), pack(b"the last mod won"));
    assert_eq!(fs::read(game.library_file("base", "pack.img")).fixture("read"), brought);
    assert_eq!(game.pack_bytes(), pack(OLD_SLOT));
    let manifest = recorded(&game);
    let edited = manifest.edited_archives.first().fixture("the edited archive is recorded");
    let mods: Vec<&str> = edited.edits.iter().map(|edit| return edit.mod_id.as_str()).collect();
    assert_eq!(mods, ["cars", "more"]);
    let placed = edited.placed.as_ref().fixture("a mod placed it");
    assert_eq!(placed.mod_id.as_deref(), Some("base"));
    assert_sound(&game);

    // The file inside the archive is as much a part of the environment as one
    // beside it: a change to it needs a rebuild.
    fs::write(game.library_file("more", SLOT_FILE), b"a newer version!").fixture("update the mod");
    let reason = rebuild_reason(&game).fixture("a rebuild is needed");
    assert!(reason.contains(PACK), "{reason}");
    game.remove();
}

#[test]
fn a_later_mod_that_replaces_an_archive_whole_replaces_its_edits_too()
{
    let game = ArchiveGame::install("environment-archive-replaced", PUTS_SLOT_IN_PACK);
    let brought = pack(b"brought by a mod");
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    game.add_mod("total", &[("pack.img", &brought)]);

    build_environment_with_options(&game.root, "p", COPYING).fixture("build");

    assert_eq!(fs::read(environment_file(&game, PACK)).fixture("read"), brought);
    assert!(recorded(&game).edited_archives.is_empty());
    assert_sound(&game);
    game.remove();
}

#[test]
fn a_refused_archive_plan_leaves_no_environment()
{
    let refused = StubStrategy::Plugin {
        needle: SLOT_FILE,
        accepted: r#"{"action":"archive-replace","archive":"data/pack.img","entry":"slot.bin",
            "edits":[{"entry":"slot.bin","replaced":true}],
            "prefix_hex":"","segments":[{"kind":"source","offset":0,"length":64}]}"#,
        refused: crate::test_support::COPIES_AND_LISTS,
    };
    let game = ArchiveGame::install("environment-refused-plan", refused);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);

    let error = build_environment_with_options(&game.root, "p", LINKING).expect_err("the plan is wrong");

    assert!(error.to_string().contains("does not hold the new file"), "{error}");
    assert_eq!(game.pack_bytes(), pack(OLD_SLOT));
    assert!(!environment_status(&game.root, "p").fixture("status").built);
    game.remove();
}

#[test]
fn a_file_the_strategy_leaves_out_is_not_in_the_environment()
{
    let game = ArchiveGame::install("environment-left-out", LEAVES_SLOT_OUT);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT), ("readme.txt", b"notes")]);

    build_environment_with_options(&game.root, "p", COPYING).fixture("build");

    assert!(!environment_file(&game, "data/slot.bin").exists());
    assert!(environment_file(&game, "data/readme.txt").is_file());
    let manifest = recorded(&game);
    let entry = manifest.overlay.iter().find(|entry| return entry.path == "data/slot.bin").fixture("recorded");
    assert_eq!(entry.kind, CowEntryKind::Skip);
    assert_sound(&game);

    // A file that turns up at its path was not put there by the build.
    fs::write(environment_file(&game, "data/slot.bin"), b"stray").fixture("write a stray file");
    let verified = verify_environment(&game.root, "p").fixture("verify");
    assert_eq!(verified.unexpected, ["data/slot.bin"]);
    game.remove();
}

#[test]
fn a_linking_game_shares_mod_files_with_the_library_unless_copies_were_asked_for()
{
    let game = ArchiveGame::install("environment-links", StubStrategy::BuiltIn("link"));
    fs::write(game.root.join("data").join("model.bin"), b"original").fixture("write the game's file");
    let model = vec![1u8; LINKABLE_BYTES];
    game.add_mod("cars", &[("model.bin", &model), ("settings.ini", b"[mod]")]);
    let library = game.library_file("cars", "model.bin");

    let report = build_environment_with_options(&game.root, "p", CowBuildOptions::default()).fixture("build");

    let placed = environment_file(&game, "data/model.bin");
    assert_eq!(fs::read(&placed).fixture("read"), model);
    assert!(link_count(&placed).fixture("a link count") > 1, "the file is the library's own");
    let settings = environment_file(&game, "data/settings.ini");
    assert_eq!(link_count(&settings).fixture("a link count"), 1, "a file the game may rewrite is a copy");
    assert!(!report.write_isolated);
    assert!(!environment_status(&game.root, "p").fixture("status").write_isolated);
    assert_eq!(fs::read(game.root.join("data").join("model.bin")).fixture("read"), b"original");
    assert_sound(&game);

    rebuild_environment_with_options(&game.root, "p", COPYING).fixture("rebuild from copies");
    fs::write(&placed, b"written in play").fixture("the game writes the file");
    assert_eq!(fs::read(&library).fixture("read"), model, "a build from copies shares nothing");
    assert!(environment_status(&game.root, "p").fixture("status").write_isolated);
    game.remove();
}

#[test]
fn an_environment_is_stale_once_the_package_deploys_differently()
{
    let mut game = ArchiveGame::install("environment-new-strategy", StubStrategy::BuiltIn("copy"));
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    build_environment_with_options(&game.root, "p", COPYING).fixture("build");
    assert_sound(&game);

    game.select(PUTS_SLOT_IN_PACK);

    assert!(environment_status(&game.root, "p").fixture("status").stale, "the mod's file belongs in the archive now");
    assert!(rebuild_reason(&game).is_some(), "and only a rebuild puts it there");
    rebuild_environment_with_options(&game.root, "p", COPYING).fixture("rebuild");
    assert_eq!(fs::read(environment_file(&game, PACK)).fixture("read"), pack(NEW_SLOT));
    assert_sound(&game);

    // The same strategy with a plugin that answers differently is a change too.
    game.select(LEAVES_SLOT_OUT);
    assert!(environment_status(&game.root, "p").fixture("status").stale);
    game.remove();
}

#[test]
fn a_game_deployed_through_an_overlay_gets_no_environment()
{
    let game = ArchiveGame::install("environment-overlay", StubStrategy::BuiltIn("overlay"));
    game.add_mod("cars", &[("model.dat", b"modded")]);

    let error = build_environment_with_options(&game.root, "p", COPYING).expect_err("the overlay deploys it");

    assert!(error.to_string().contains("overlay"), "{error}");
    assert!(!environment_status(&game.root, "p").fixture("status").built);
    game.remove();
}
