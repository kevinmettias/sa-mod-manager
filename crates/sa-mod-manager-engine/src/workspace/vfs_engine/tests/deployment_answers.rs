//! Tests that a VFS launch shows the game each mod file where the package's deployment strategy puts it, as a run does.

use super::*;
use super::super::super::vfs_plan::{VfsMountPlan, collect_vfs_mount_plan};
use crate::test_support::{ArchiveGame, COPIES_AND_LISTS, LEAVES_SLOT_OUT, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE, StubStrategy, pack};

const NEW_SLOT: &[u8; 16] = b"the mod's bytes!";
const LATER_SLOT: &[u8; 16] = b"the last mod won";
const OLD_SLOT: &[u8; 16] = b"the game's bytes";

/// Where the mod's file would lie if the strategy copied it.
const LOOSE_SLOT: &str = "data/slot.bin";

fn mounted(game: &ArchiveGame) -> (VfsMountPlan, StagedOverlay)
{
    let plan = collect_vfs_mount_plan(&game.root, "p").fixture("plan the mounts");
    let staged = StagedOverlay::build(&game.root, &plan).fixture("stage the overlay");
    return (plan, staged);
}

/// What the game reads at `path` while the plan is mounted: the staged folder
/// lies over the mods' own, the last of them first, and those over the game.
fn seen(game: &ArchiveGame, mounted: &(VfsMountPlan, StagedOverlay), path: &str) -> Option<Vec<u8>>
{
    let (plan, staged) = mounted;
    let in_mounts = plan.mounts.iter().rev().filter_map(|mount| {
        let inside = path.strip_prefix(&mount.target)?.trim_start_matches('/');
        return Some(Path::new(&mount.source).join(inside));
    });
    return std::iter::once(staged.folder().join(path))
        .chain(in_mounts)
        .chain(std::iter::once(game.root.join(path)))
        .find(|file| return file.is_file())
        .map(|file| return fs::read(file).fixture("read what the game sees"));
}

/// Every file of the game's own data folder and of the mod library.
fn files_a_launch_may_not_change(game: &ArchiveGame) -> BTreeMap<PathBuf, Vec<u8>>
{
    return [game.root.join("data"), state_directory(&game.root).join("library")]
        .iter()
        .flat_map(|folder| return collect_files_recursive(folder).unwrap_or_default())
        .map(|file| {
            let bytes = fs::read(&file).fixture("read the file");
            return (file, bytes);
        })
        .collect();
}

fn launch_refusal(game: &ArchiveGame) -> String
{
    let options = VfsLaunchOptions {
        accept_live: false,
        allow_cloud: false,
        verify: false,
        allow_existing_writes: true,
        manage_saves: false,
        save_set: None,
        force: ForceMode::Unforced,
    };
    return launch_profile_via_vfs(&game.root, "p", options)
        .err()
        .map_or_else(String::new, |refusal| return refusal.to_string());
}

#[test]
fn a_file_the_strategy_leaves_out_is_not_mounted_and_the_plan_says_so()
{
    // The whole folder was mounted, so the game saw a file no run places.
    let game = ArchiveGame::install("vfs-left-out", LEAVES_SLOT_OUT);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT), ("readme.txt", b"notes")]);

    let shown = mounted(&game);

    assert_eq!(seen(&game, &shown, LOOSE_SLOT), None);
    assert_eq!(seen(&game, &shown, "data/readme.txt").as_deref(), Some(b"notes".as_slice()));
    assert_eq!(seen(&game, &shown, PACK), Some(pack(OLD_SLOT)));
    let notes = &shown.0.notes;
    assert!(notes.iter().any(|note| return note.contains("cars") && note.contains(LOOSE_SLOT)), "{notes:?}");
    drop(shown);
    game.remove();
}

#[test]
fn a_file_the_strategy_puts_into_an_archive_is_seen_inside_it()
{
    let game = ArchiveGame::install("vfs-archive-entry", PUTS_SLOT_IN_PACK);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT), ("readme.txt", b"notes")]);
    game.add_mod("more", &[(SLOT_FILE, LATER_SLOT)]);
    let before = files_a_launch_may_not_change(&game);

    let shown = mounted(&game);

    assert_eq!(seen(&game, &shown, PACK), Some(pack(LATER_SLOT)), "the later mod's file is the entry");
    assert_eq!(seen(&game, &shown, LOOSE_SLOT), None, "and lies nowhere as a file of its own");
    assert_eq!(seen(&game, &shown, "data/readme.txt").as_deref(), Some(b"notes".as_slice()));
    drop(shown);
    assert_eq!(files_a_launch_may_not_change(&game), before);
    assert_eq!(game.leftovers(&game.root), Vec::<PathBuf>::new());
    game.remove();
}

#[test]
fn looking_at_a_plan_names_the_edited_archive_without_making_it()
{
    let game = ArchiveGame::install("vfs-archive-plan", PUTS_SLOT_IN_PACK);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);

    let plan = collect_vfs_mount_plan(&game.root, "p").fixture("plan the mounts");

    let archive = plan.archives.first().fixture("the edited archive");
    assert_eq!((plan.archives.len(), archive.target.as_str()), (1, PACK));
    let edits: Vec<(&str, &str)> =
        archive.edits.iter().map(|edit| return (edit.mod_id.as_str(), edit.entry.as_str())).collect();
    assert_eq!(edits, [("cars", SLOT_FILE)]);
    assert!(!state_directory(&game.root).join("tmp").join("vfs-archives").exists());
    game.remove();
}

#[test]
fn the_edited_copy_is_made_again_only_when_what_it_is_made_from_changed()
{
    let mut game = ArchiveGame::install("vfs-archive-reuse", PUTS_SLOT_IN_PACK);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    let copy = |game: &ArchiveGame| {
        let shown = mounted(game);
        let path = shown.1.archives.first().fixture("the edited archive").path.clone();
        let written = fs::metadata(&path).and_then(|metadata| return metadata.modified()).fixture("its time");
        return (written, fs::read(path).fixture("read the copy"));
    };

    let first = copy(&game);
    assert_eq!(first.1, pack(NEW_SLOT));
    assert_eq!(copy(&game), first, "the same file, not one written again");

    fs::write(game.library_file("cars", SLOT_FILE), LATER_SLOT).fixture("update the mod");
    let updated = copy(&game);
    assert_eq!(updated.1, pack(LATER_SLOT));

    let other_game_file = [b"another archive!".as_slice(), b"first file bytes", OLD_SLOT, b"last file's data"].concat();
    fs::write(game.pack_path(), &other_game_file).fixture("update the game");
    let expected = [b"another archive!".as_slice(), b"first file bytes", LATER_SLOT, b"last file's data"].concat();
    assert_eq!(copy(&game).1, expected);

    // A package that now copies the file has no edited archive, and the copy
    // made before goes.
    game.select(StubStrategy::BuiltIn("copy"));
    let shown = mounted(&game);
    assert_eq!(seen(&game, &shown, PACK), Some(other_game_file));
    assert_eq!(seen(&game, &shown, LOOSE_SLOT).as_deref(), Some(LATER_SLOT.as_slice()));
    let copies = state_directory(&game.root).join("tmp").join("vfs-archives").join("p");
    assert_eq!(collect_files_recursive(&copies).unwrap_or_default(), Vec::<PathBuf>::new());
    drop(shown);
    game.remove();
}

#[test]
fn an_archive_a_mod_brings_is_the_one_that_is_edited()
{
    let game = ArchiveGame::install("vfs-archive-brought", PUTS_SLOT_IN_PACK);
    let brought = [b"a mod's archive!".as_slice(), b"first file bytes", OLD_SLOT, b"last file's data"].concat();
    let edited = [b"a mod's archive!".as_slice(), b"first file bytes", LATER_SLOT, b"last file's data"].concat();
    // What `cars` puts into the game's archive goes with that archive.
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    game.add_mod("total", &[("pack.img", &brought)]);
    let before = files_a_launch_may_not_change(&game);
    let shown = mounted(&game);
    assert_eq!(seen(&game, &shown, PACK), Some(brought));
    drop(shown);
    assert_eq!(files_a_launch_may_not_change(&game), before);

    game.add_mod("more", &[(SLOT_FILE, LATER_SLOT)]);
    let before = files_a_launch_may_not_change(&game);
    let shown = mounted(&game);
    assert_eq!(seen(&game, &shown, PACK), Some(edited));
    drop(shown);
    assert_eq!(files_a_launch_may_not_change(&game), before, "the library's archive is only read");
    game.remove();
}

#[test]
fn a_file_for_an_archive_nobody_has_refuses_the_plan()
{
    let strategy = StubStrategy::Plugin {
        needle: SLOT_FILE,
        accepted: r#"{"action":"archive-replace","archive":"data/none.img","entry":"slot.bin"}"#,
        refused: COPIES_AND_LISTS,
    };
    let game = ArchiveGame::install("vfs-archive-missing", strategy);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);

    let refusal = launch_refusal(&game);

    assert!(refusal.contains(LOOSE_SLOT) && refusal.contains("data/none.img"), "{refusal}");
    game.remove();
}

#[test]
fn a_strategy_that_fails_stops_the_launch_with_its_reason()
{
    let strategy = StubStrategy::Plugin {
        needle: SLOT_FILE,
        accepted: r#"{"action":"teleport"}"#,
        refused: COPIES_AND_LISTS,
    };
    let game = ArchiveGame::install("vfs-strategy-fails", strategy);
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);
    let before = files_a_launch_may_not_change(&game);

    let refusal = launch_refusal(&game);

    assert!(refusal.contains("teleport"), "{refusal}");
    assert_eq!(files_a_launch_may_not_change(&game), before);
    game.remove();
}

#[test]
fn a_game_deployed_through_an_overlay_mounts_every_file_at_its_own_path()
{
    let game = ArchiveGame::install("vfs-overlay-strategy", StubStrategy::BuiltIn("overlay"));
    game.add_mod("cars", &[(SLOT_FILE, NEW_SLOT)]);

    let shown = mounted(&game);

    assert_eq!(seen(&game, &shown, LOOSE_SLOT).as_deref(), Some(NEW_SLOT.as_slice()));
    drop(shown);
    game.remove();
}
