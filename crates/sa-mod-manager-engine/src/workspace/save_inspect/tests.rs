//! Two games that each ship their own save and archive readers, driven through
//! the operations the manager runs on saves and archives.

use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::workspace::save_sets::{manifest_for_root, set_file_mtime_nanos};

const SAVE_TIME_NANOS: u64 = 1_700_000_000_000_000_000;

/// One answer to every question the host asks a save or archive reader. It
/// names the game, and dates the asked save by `played`.
fn answer(game: &str, played: u64) -> String
{
    return serde_json::json!({
        "file": "stub", "bytes": 1, "block_markers": 0, "version": 1, "confidence": [],
        "save_name": game, "checksum_ok": true,
        "metadata": { "name": game, "checksum_ok": true },
        "blocks": [], "padding_start": 0, "stored_checksum": 0, "notes": [game],
        "valid": true, "problems": [game], "entries": [],
        "is_save_name": true, "key": [played, 0],
    })
    .to_string();
}

/// A game whose readers sign their answers with its id. Of two equally dated
/// saves it played the one named `newest` last.
fn write_game(fixture: &Path, id: &str, newest: &str) -> PathBuf
{
    let game = StubGame {
        id,
        operations: &["save_metadata", "save_codec", "save_recency", "archive_format"],
        needle: &format!(r#""path":"{newest}""#),
        accepted: &answer(id, 9),
        refused: &answer(id, 1),
        capabilities: &[],
    };
    game.write(&fixture.join("packages"));
    game.declare_archives(&fixture.join("packages"), "pak");
    let root = fixture.join(id);
    game.install(&root);
    fs::create_dir_all(root.join("saves")).fixture("create the save folder");
    for name in ["a.sav", "b.sav"]
    {
        let save = root.join("saves").join(name);
        fs::write(&save, id).fixture("write a save");
        set_file_mtime_nanos(&save, SAVE_TIME_NANOS).fixture("date a save");
    }
    fs::write(root.join("cars.pak"), id).fixture("write an archive");
    return root;
}

#[test]
fn two_games_with_their_own_readers_each_have_their_files_read_by_their_own()
{
    let fixture = test_fixture_root("two-games-readers");
    let games = [
        ("alpha-game", "a.sav", write_game(&fixture, "alpha-game", "a.sav")),
        ("beta-game", "b.sav", write_game(&fixture, "beta-game", "b.sav")),
    ];
    let packages = AddedPackages::load(&fixture.join("packages"));

    for (id, newest, root) in &games
    {
        let save = root.join("saves").join("a.sav");
        for game in [None, Some(root.as_path())]
        {
            let info = inspect_save_file(&save, game).fixture("inspect the save");
            assert_eq!(info.save_name.as_deref(), Some(*id));
            let parsed = crate::workspace::read_save(&save, game).fixture("read the save");
            assert_eq!(parsed.notes, [id.to_string()]);
            let archive = inspect_archive(&root.join("cars.pak"), game, 1, None)
                .fixture("inspect the archive");
            assert_eq!(archive.problems, [id.to_string()]);
        }
        let metadata = SaveMetadataReader::for_game(root)
            .fixture("the lookup answers")
            .fixture("the game reads metadata")
            .metadata(&save)
            .fixture("read the metadata")
            .fixture("the save has metadata");
        assert_eq!(metadata.name.as_deref(), Some(*id));

        // Which of two equally dated saves is newest is the game's own answer.
        let manifest = manifest_for_root(root, &root.join("saves"), "saves").fixture("manifest");
        let latest = manifest
            .files
            .iter()
            .max_by_key(|file| return file.mtime_unix_nanos)
            .fixture("the folder holds saves");
        assert_eq!(latest.path, *newest, "the newest save of {id}");
        assert!(latest.mtime_unix_nanos > Some(SAVE_TIME_NANOS), "it is dated after the other");
    }
    // Asked about no game, every package is there with its own codec.
    let loaded = crate::capabilities::package_store::platform_packages().fixture("read the packages");
    let codecs = crate::workspace::SaveCodec::of_packages(&loaded);
    for (id, ..) in &games
    {
        assert_eq!(codecs.iter().filter(|(package, _)| return package == id).count(), 1, "the codec of {id}");
    }
    drop(packages);
    remove_fixture_tree(&fixture);
}
