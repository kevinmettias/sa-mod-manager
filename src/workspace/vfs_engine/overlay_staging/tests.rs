//! Tests of the staged overlay: what it holds, what it leaves alone, and when an edited archive is made again.

use super::super::edited_archives::archives_changed_in_play;
use super::super::super::vfs_plan::{VfsArchiveEdit, VfsEditedArchive, VfsFile};
use super::*;
use crate::test_support::{ArchiveGame, FixtureValue as _, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE, pack};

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
}
