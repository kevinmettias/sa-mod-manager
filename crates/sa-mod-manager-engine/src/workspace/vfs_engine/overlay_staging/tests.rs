//! Tests of the staged overlay: what it holds, what it leaves alone, and when an edited archive is made again.

use super::super::edited_archives::archives_changed_in_play;
use super::super::super::vfs_plan::{VfsArchiveEdit, VfsEditedArchive, VfsFile};
use super::*;
use crate::prelude::collect_files_recursive;
use crate::test_support::{
    ArchiveGame, FixtureValue as _, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE, pack, remove_fixture_tree, test_fixture_root,
};

const SLOT: &[u8; 16] = b"the mod's bytes!";
const OTHER_SLOT: &[u8; 16] = b"some other bytes";

/// A plan that puts one mod's `slot.bin` into the game's archive.
fn plan_with_an_edit(game: &ArchiveGame, payload: &Path) -> VfsMountPlan
{
    return VfsMountPlan {
        profile: "p".to_string(),
        game_root: game.root.display().to_string(),
        mounts: Vec::new(),
        files: Vec::new(),
        archives: vec![VfsEditedArchive {
            target: PACK.to_string(),
            archive: game.pack_path().display().to_string(),
            edits: vec![VfsArchiveEdit {
                mod_id: "m".to_string(),
                entry: SLOT_FILE.to_string(),
                payload: payload.display().to_string(),
            }],
        }],
        notes: Vec::new(),
    };
}

/// A mod's `slot.bin`, beside the game.
fn payload_of(game: &ArchiveGame, bytes: &[u8]) -> PathBuf
{
    let payload = state_directory(&game.root).join("library").join("m").join(SLOT_FILE);
    fs::create_dir_all(containing_directory(&payload)).fixture("the mod's folder");
    fs::write(&payload, bytes).fixture("the mod's file");
    return payload;
}

#[test]
fn a_single_file_is_staged_at_its_path_in_the_game_and_goes_with_the_overlay()
{
    let game = ArchiveGame::install("vfs-stage-file", PUTS_SLOT_IN_PACK);
    let source = payload_of(&game, SLOT);
    let mut plan = plan_with_an_edit(&game, &source);
    plan.archives.clear();
    plan.files.push(VfsFile {
        mod_id: "m".to_string(),
        load_order: 0,
        source: source.display().to_string(),
        target: "data/loose/slot.bin".to_string(),
        kind: "direct".to_string(),
    });

    let staged = StagedOverlay::build(&game.root, &plan).fixture("stage the file");
    let folder = staged.folder().to_path_buf();
    assert_eq!(fs::read(folder.join("data/loose/slot.bin")).fixture("the staged file"), SLOT);
    assert!(!game.root.join("data/loose").exists(), "the game's own folder stays as it is");

    drop(staged);
    assert!(!folder.exists());
    assert!(source.exists(), "the mod's file is only read");
    game.remove();
}

#[test]
fn a_file_whose_path_leaves_the_game_is_refused()
{
    let game = ArchiveGame::install("vfs-stage-escape", PUTS_SLOT_IN_PACK);
    let source = payload_of(&game, SLOT);
    let mut plan = plan_with_an_edit(&game, &source);
    plan.archives.clear();
    plan.files.push(VfsFile {
        mod_id: "m".to_string(),
        load_order: 0,
        source: source.display().to_string(),
        target: "../outside.bin".to_string(),
        kind: "direct".to_string(),
    });

    let refusal = StagedOverlay::build(&game.root, &plan).expect_err("a path outside the game").to_string();
    assert!(refusal.contains("../outside.bin"), "{refusal}");
    game.remove();
}

#[test]
fn an_edited_archive_is_staged_and_the_games_own_stays_as_it_is()
{
    let game = ArchiveGame::install("vfs-stage-archive", PUTS_SLOT_IN_PACK);
    let before = game.pack_bytes();
    let plan = plan_with_an_edit(&game, &payload_of(&game, SLOT));

    let staged = StagedOverlay::build(&game.root, &plan).fixture("stage the archive");

    assert_eq!(fs::read(staged.folder().join(PACK)).fixture("the staged archive"), pack(SLOT));
    assert_eq!(game.pack_bytes(), before);
    assert!(archives_changed_in_play(&staged.archives).is_empty());
    drop(staged);
    game.remove();
}

#[test]
fn an_edited_archive_is_kept_until_what_it_is_made_from_changes()
{
    let game = ArchiveGame::install("vfs-keep-archive", PUTS_SLOT_IN_PACK);
    let plan = plan_with_an_edit(&game, &payload_of(&game, SLOT));
    let made = |plan: &VfsMountPlan| {
        let staged = StagedOverlay::build(&game.root, plan).fixture("stage the archive");
        return staged.archives.first().fixture("one archive").path.clone();
    };

    let first = made(&plan);
    assert_eq!(made(&plan), first, "nothing changed, so the copy is used again");

    payload_of(&game, OTHER_SLOT);
    let second = made(&plan);
    assert_ne!(second, first);
    assert_eq!(fs::read(&second).fixture("the new copy"), pack(OTHER_SLOT));
    assert!(!first.exists(), "a copy the profile no longer uses is removed");
    game.remove();
}

#[test]
fn an_archive_the_game_wrote_into_is_named_and_made_again()
{
    let game = ArchiveGame::install("vfs-written-archive", PUTS_SLOT_IN_PACK);
    let plan = plan_with_an_edit(&game, &payload_of(&game, SLOT));

    let staged = StagedOverlay::build(&game.root, &plan).fixture("stage the archive");
    fs::write(staged.folder().join(PACK), b"a game wrote a shorter file here").fixture("write into the mounted file");
    let changed = archives_changed_in_play(&staged.archives);
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed.first().is_some_and(|line| return line.contains(PACK)), "{changed:?}");
    drop(staged);

    let again = StagedOverlay::build(&game.root, &plan).fixture("stage it again");
    assert_eq!(fs::read(again.folder().join(PACK)).fixture("the staged archive"), pack(SLOT));
    drop(again);
    game.remove();
}

const SECTOR: usize = 2048;

/// A `VER2` archive of two files, each of one sector.
fn sector_archive(first: &[u8], second: &[u8]) -> Vec<u8>
{
    let mut archive = b"VER2".to_vec();
    archive.extend(2u32.to_le_bytes());
    for (name, sector) in [("one.dff", 1u32), ("two.txd", 2)]
    {
        archive.extend(sector.to_le_bytes());
        archive.extend(1u32.to_le_bytes());
        let mut field = name.as_bytes().to_vec();
        field.resize(24, 0);
        archive.extend(field);
    }
    archive.resize(SECTOR, 0);
    archive.extend(sector_of(first));
    archive.extend(sector_of(second));
    return archive;
}

fn sector_of(bytes: &[u8]) -> Vec<u8>
{
    let mut sector = bytes.to_vec();
    sector.resize(SECTOR, 0);
    return sector;
}

#[test]
fn a_shipped_packages_own_plugin_makes_the_edited_copy()
{
    // The stub plugin answers without reading, so it cannot notice a copy that
    // is written, or checked, in the wrong folder.
    let root = test_fixture_root("vfs-shipped-archive");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the executable");
    let archive = root.join("models").join("cars.img");
    let original = sector_archive(b"the first model", b"the game's texture");
    let payload = state_directory(&root).join("library").join("m").join("two.txd");
    for (path, bytes) in [(&archive, original.as_slice()), (&payload, b"the mod's texture")]
    {
        fs::create_dir_all(containing_directory(path)).fixture("create the folder");
        fs::write(path, bytes).fixture("write the file");
    }
    let plan = VfsMountPlan {
        profile: "p".to_string(),
        game_root: root.display().to_string(),
        mounts: Vec::new(),
        files: Vec::new(),
        archives: vec![VfsEditedArchive {
            target: "models/cars.img".to_string(),
            archive: archive.display().to_string(),
            edits: vec![VfsArchiveEdit {
                mod_id: "m".to_string(),
                entry: "two.txd".to_string(),
                payload: payload.display().to_string(),
            }],
        }],
        notes: Vec::new(),
    };

    let staged = StagedOverlay::build(&root, &plan).fixture("stage the archive");

    let edited = fs::read(staged.folder().join("models").join("cars.img")).fixture("the staged archive");
    let holds = |bytes: &[u8]| return edited.chunks(SECTOR).any(|sector| return sector == sector_of(bytes).as_slice());
    assert!(holds(b"the mod's texture"), "the mod's file is in the archive");
    assert!(holds(b"the first model"), "and so is the game's other file");
    assert_eq!(fs::read(&archive).fixture("read the game's archive"), original);
    let beside = collect_files_recursive(&root.join("models")).fixture("list the game's folder");
    assert_eq!(beside, [archive], "nothing was written beside the game's archive");
    drop(staged);
    remove_fixture_tree(&root);
}
