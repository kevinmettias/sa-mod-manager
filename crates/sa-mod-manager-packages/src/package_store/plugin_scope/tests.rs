//! Lookups with packages for several games loaded: each game keeps its own
//! plugins, and a file with no known game goes to the one that owns it.

use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

/// The readers of save and archive formats, which every game may ship itself.
const FORMAT_READERS: [PluginOperation; 4] = [
    PluginOperation::SaveMetadata,
    PluginOperation::SaveCodec,
    PluginOperation::SaveRecency,
    PluginOperation::ArchiveFormat,
];
const FORMAT_READER_IDS: &[&str] =
    &["save_metadata", "save_codec", "save_recency", "archive_format"];

/// A game whose plugin reads every format and recognises nothing.
fn game<'a>(id: &'a str) -> StubGame<'a>
{
    return StubGame {
        id,
        operations: FORMAT_READER_IDS,
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[],
    };
}

/// A game whose save codec reads the files that hold `needle_hex`.
fn game_reading<'a>(id: &'a str, needle_hex: &'a str) -> StubGame<'a>
{
    return StubGame {
        needle: needle_hex,
        accepted: r#"{"blocks":[]}"#,
        refused: r#"{"error":"not my save"}"#,
        ..game(id)
    };
}

/// Write the packages, an install of each game under its id, and load them.
fn load_games(fixture: &Path, games: &[&StubGame<'_>]) -> AddedPackages
{
    for game in games
    {
        game.write(&fixture.join("packages"));
        if game.operations.contains(&"archive_format")
        {
            game.declare_archives(&fixture.join("packages"), "pak");
        }
        game.install(&fixture.join(game.id));
    }
    return AddedPackages::load(&fixture.join("packages"));
}

fn write_file(path: &Path, bytes: &[u8]) -> PathBuf
{
    fs::create_dir_all(path.parent().fixture("a containing folder")).fixture("create the folder");
    fs::write(path, bytes).fixture("write the file");
    return path.to_path_buf();
}

fn plugin_id(scope: PluginScope<'_>, operation: PluginOperation) -> Option<String>
{
    return resolve_operation_plugin(scope, operation)
        .fixture("the lookup answers")
        .map(|plugin| return plugin.id.as_str().to_string());
}

#[test]
fn two_games_that_declare_the_same_operations_each_resolve_their_own_plugin()
{
    let fixture = test_fixture_root("scope-two-games");
    let games = [&game("alpha-game"), &game("beta-game")];
    let packages = load_games(&fixture, &games);

    for operation in FORMAT_READERS
    {
        for game in games
        {
            assert_eq!(
                plugin_id(PluginScope::GameRoot(&fixture.join(game.id)), operation),
                Some(game.plugin_id()),
                "{operation} of {}",
                game.id
            );
        }
    }
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_game_without_a_plugin_never_gets_another_games_plugin()
{
    let fixture = test_fixture_root("scope-no-plugin");
    let without = StubGame { operations: &["propose_operations"], ..game("gamma-game") };
    let packages = load_games(&fixture, &[&game("alpha-game"), &without]);
    let unknown_game = fixture.join("no-known-game");
    fs::create_dir_all(&unknown_game).fixture("create a folder no package knows");

    for operation in FORMAT_READERS
    {
        assert_eq!(plugin_id(PluginScope::GameRoot(&fixture.join("gamma-game")), operation), None);
        assert_eq!(plugin_id(PluginScope::GameRoot(&unknown_game), operation), None);
    }
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_package_of_no_game_answers_only_for_games_without_their_own_plugin()
{
    let fixture = test_fixture_root("scope-shared-package");
    let packages_root = fixture.join("packages");
    let shared = StubGame { operations: &["save_codec"], ..game("shared-reader") };
    let other_shared = StubGame { operations: &["save_codec"], ..game("other-reader") };
    let without = StubGame { operations: &["propose_operations"], ..game("gamma-game") };
    shared.write_shared(&packages_root);
    let packages = load_games(&fixture, &[&game("alpha-game"), &without]);

    let codec_of = |id: &str| {
        return resolve_operation_plugin(
            PluginScope::GameRoot(&fixture.join(id)),
            PluginOperation::SaveCodec,
        )
        .map(|plugin| return plugin.map(|plugin| return plugin.id.as_str().to_string()));
    };
    assert_eq!(codec_of("alpha-game").fixture("own codec"), Some("alpha-game.stub".to_string()));
    assert_eq!(codec_of("gamma-game").fixture("shared codec"), Some(shared.plugin_id()));
    drop(packages);

    // A second shared reader is a choice for the game to make, by depending on
    // one of them.
    other_shared.write_shared(&packages_root);
    let packages = AddedPackages::load(&packages_root);
    let error = codec_of("gamma-game").expect_err("two shared readers are ambiguous").to_string();
    assert!(error.contains("shared-reader") && error.contains("other-reader"), "{error}");
    drop(packages);
    without.write_depending_on(&packages_root, &["other-reader"]);
    let packages = AddedPackages::load(&packages_root);
    assert_eq!(codec_of("gamma-game").fixture("own choice"), Some(other_shared.plugin_id()));
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_file_belongs_to_the_game_whose_folder_it_lies_in()
{
    let fixture = test_fixture_root("scope-folder");
    let in_documents = [("saves", "[saves]\ndocuments_folders = [[\"Studio\", \"Beta Saves\"]]\n")];
    let beta = StubGame { capabilities: &in_documents, ..game("beta-game") };
    let packages = load_games(&fixture, &[&game("alpha-game"), &beta]);

    let in_game = write_file(&fixture.join("alpha-game/data/any.dat"), b"any");
    let in_save_folder = write_file(&fixture.join("Backup/Studio/beta saves/any.dat"), b"any");
    for operation in FORMAT_READERS
    {
        let expected = Some("alpha-game.stub".to_string());
        assert_eq!(plugin_id(PluginScope::SaveFile(&in_game), operation), expected);
        assert_eq!(plugin_id(PluginScope::ArchiveFile(&in_game), operation), expected);
        assert_eq!(
            plugin_id(PluginScope::SaveFile(&in_save_folder), operation),
            Some("beta-game.stub".to_string()),
            "a copy of the save folder still belongs to its game"
        );
    }
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_file_belongs_to_the_game_whose_rules_name_it()
{
    let fixture = test_fixture_root("scope-rules");
    let by_rules = [
        ("saves", "[saves]\nsuffixes = [\".alphasave\"]\n"),
        ("compatibility", "[content]\narchive_extensions = [\"alphapak\"]\n"),
    ];
    // The strategy of this game's saves is its plugin, which knows one name.
    let by_plugin = [
        ("saves", "[saves]\nstrategy = \"beta-saves\"\n"),
        (
            "strategies",
            "[[strategy]]\nid = \"beta-saves\"\nconcern = \"saves\"\nplugin = \"beta-game.stub\"\n",
        ),
    ];
    let alpha = StubGame { capabilities: &by_rules, ..game("alpha-game") };
    let beta = StubGame {
        id: "beta-game",
        operations: &["save_metadata", "save_codec", "save_recency", "archive_format", "resolve_saves"],
        needle: r#""name":"career.dat""#,
        accepted: r#"{"matches":true}"#,
        refused: r#"{"matches":false}"#,
        capabilities: &by_plugin,
    };
    let packages = load_games(&fixture, &[&alpha, &beta]);

    let save = write_file(&fixture.join("elsewhere/one.alphasave"), b"any");
    let archive = write_file(&fixture.join("elsewhere/cars.AlphaPak"), b"any");
    let career = write_file(&fixture.join("elsewhere/career.dat"), b"any");
    let alphas = Some("alpha-game.stub".to_string());
    assert_eq!(plugin_id(PluginScope::SaveFile(&save), PluginOperation::SaveCodec), alphas);
    assert_eq!(plugin_id(PluginScope::ArchiveFile(&archive), PluginOperation::ArchiveFormat), alphas);
    assert_eq!(
        plugin_id(PluginScope::SaveFile(&career), PluginOperation::SaveCodec),
        Some("beta-game.stub".to_string())
    );
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn the_plugins_decide_about_a_file_no_rule_names()
{
    let fixture = test_fixture_root("scope-bytes");
    let packages = load_games(
        &fixture,
        &[&game_reading("alpha-game", "414c5048"), &game_reading("beta-game", "42455441")],
    );
    let codec = PluginOperation::SaveCodec;

    let one = write_file(&fixture.join("elsewhere/one.bin"), b"..BETA..");
    assert_eq!(plugin_id(PluginScope::SaveFile(&one), codec), Some("beta-game.stub".to_string()));

    let both = write_file(&fixture.join("elsewhere/both.bin"), b"ALPH..BETA");
    let error = resolve_operation_plugin(PluginScope::SaveFile(&both), codec)
        .expect_err("two owners are ambiguous")
        .to_string();
    for part in ["alpha-game", "beta-game", "both.bin", "--game <game folder>"]
    {
        assert!(error.contains(part), "`{part}` in {error}");
    }
    let alpha_root = fixture.join("alpha-game");
    assert_eq!(
        plugin_id(PluginScope::for_save(&both, Some(&alpha_root)), codec),
        Some("alpha-game.stub".to_string()),
        "naming the game settles it"
    );

    let neither = write_file(&fixture.join("elsewhere/neither.bin"), b"other");
    assert_eq!(plugin_id(PluginScope::SaveFile(&neither), codec), None);
    let error = require_operation_plugin(PluginScope::SaveFile(&neither), codec, "a save codec")
        .expect_err("nobody reads the file")
        .to_string();
    for part in ["neither.bin", "alpha-game: not my save", "beta-game: not my save", "--game"]
    {
        assert!(error.contains(part), "`{part}` in {error}");
    }
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn an_operation_a_game_owns_is_refused_without_a_game_or_a_file()
{
    let fixture = test_fixture_root("scope-tools");
    let tool = |id| return StubGame { operations: &["special_k"], ..game(id) };
    let packages = load_games(&fixture, &[&tool("alpha-game"), &tool("beta-game")]);

    for operation in PluginOperation::ALL
    {
        if operation.owner() == OperationOwner::Game
        {
            assert!(
                resolve_operation_plugin(PluginScope::Shared, operation).is_err(),
                "{operation} needs a game"
            );
        }
    }
    // A tool several games ship is settled by the game it is asked about.
    let error = resolve_tool_plugin(None, PluginOperation::SpecialK)
        .expect_err("several games ship the tool")
        .to_string();
    assert!(error.contains("alpha-game") && error.contains("beta-game"), "{error}");
    let beta_folder = fixture.join("beta-game");
    let plugin = resolve_tool_plugin(Some(&beta_folder), PluginOperation::SpecialK)
        .fixture("the game settles it")
        .fixture("a plugin");
    assert_eq!(plugin.id.as_str(), "beta-game.stub");
    drop(packages);
    remove_fixture_tree(&fixture);
}

/// A layout for the files that end in `.sav`.
const SAVE_LAYOUT: &str = "[[format]]\nid = \"only\"\nmatch = { name_glob = \"*.sav\", size = 4 }\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n";

/// The package whose layout reads the save for the game at `root`.
fn layout_owner(root: &Path, save: &str, size: u64) -> Option<String>
{
    let packages = platform_packages().fixture("the package folders").for_game_root(root);
    return crate::save_layout::unique_package_layout(&packages, save, size)
        .fixture("the layouts can be read")
        .map(|(record, _)| return record.id.clone());
}

#[test]
fn a_shared_save_layout_serves_the_games_that_depend_on_it_and_no_other()
{
    let fixture = test_fixture_root("scope-shared-layout");
    let packages_root = fixture.join("packages");
    let layout = [("save-layout", SAVE_LAYOUT)];
    let of_editions = StubGame { operations: &["propose_operations"], capabilities: &layout, ..game("edition-saves") };
    of_editions.write_shared(&packages_root);
    let games = [game("first-edition"), game("second-edition"), game("other-game")];
    for game in &games
    {
        let depends: &[&str] = if game.id == "other-game" { &[] } else { &["edition-saves"] };
        game.write_depending_on(&packages_root, depends);
        game.declare_archives(&packages_root, "pak");
        game.install(&fixture.join(game.id));
    }
    let packages = AddedPackages::load(&packages_root);

    let owner = |id: &str| return layout_owner(&fixture.join(id), "one.sav", 4);
    assert_eq!(owner("first-edition").as_deref(), Some("edition-saves"));
    assert_eq!(owner("second-edition").as_deref(), Some("edition-saves"));
    assert_eq!(owner("other-game"), None);
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_save_a_shared_layout_describes_belongs_to_the_game_that_uses_it()
{
    let fixture = test_fixture_root("scope-shared-layout-owner");
    let packages_root = fixture.join("packages");
    let layout = [("save-layout", SAVE_LAYOUT)];
    StubGame { operations: &["propose_operations"], capabilities: &layout, ..game("shared-saves") }
        .write_shared(&packages_root);
    for (id, depends) in [("alpha-game", &["shared-saves"] as &[&str]), ("beta-game", &[])]
    {
        game(id).write_depending_on(&packages_root, depends);
        game(id).declare_archives(&packages_root, "pak");
    }
    let packages = AddedPackages::load(&packages_root);

    let save = write_file(&fixture.join("elsewhere/one.sav"), b"four");
    assert_eq!(
        plugin_id(PluginScope::SaveFile(&save), PluginOperation::SaveCodec),
        Some("alpha-game.stub".to_string())
    );
    drop(packages);
    remove_fixture_tree(&fixture);
}
