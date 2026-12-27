//! Tests for deployment strategies: hardlink materialization and
//! package-contributed plugin actions, including archive modification.

use crate::test_support::{
    ArchiveGame, LINKABLE_BYTES, PUTS_SLOT_IN_PACK, SLOT_FILE, StubStrategy, pack, remove_fixture_tree, stub_plugin,
    test_fixture_root,
};
use super::*;

fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf)
{
    let root = test_fixture_root(name);
    let source = root.join("source");
    let target = root.join("target");
    let backup_root = root.join(".sa-mod-manager").join("backups").join("tx");
    let journal_path = root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    fs::create_dir_all(&source).expect("create source fixture");
    fs::create_dir_all(&target).expect("create target fixture");
    fs::create_dir_all(&backup_root).expect("create backup fixture");
    fs::create_dir_all(journal_path.parent().expect("journal parent"))
        .expect("create journal fixture");
    return (root, source, target, backup_root, journal_path);
}

#[test]
fn link_deployment_hardlinks_files_and_records_them_for_rollback()
{
    let (root, source, target, backup_root, journal_path) = setup("link-deploy");
    let source_file = source.join("model.dff");
    fs::write(&source_file, b"linked-bytes").expect("write source");
    let mut journal = fs::File::create(&journal_path).expect("create journal");
    let deployment = DeploymentExecution::for_strategy(
        &root,
        crate::game::DeploymentStrategy::Link,
    )
    .expect("resolve link strategy");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment,
    };
    apply_copy_tree_with_journal(&source, &target, &mut context).expect("link deploy");
    drop(journal);
    let dest = target.join("model.dff");
    assert_eq!(fs::read(&dest).expect("read dest"), b"linked-bytes");
    let probe = root.join("link-probe");
    let probe_link = root.join("link-probe-2");
    fs::write(&probe, b"probe").expect("write hardlink probe");
    let supports_hardlinks = fs::hard_link(&probe, &probe_link).is_ok();
    let _ = fs::remove_file(&probe);
    let _ = fs::remove_file(&probe_link);
    if supports_hardlinks
    {
        fs::write(&source_file, b"mutated-through-link").expect("write source");
        assert_eq!(
            fs::read(&dest).expect("read dest"),
            b"mutated-through-link",
            "link deployment must share storage with the mod source"
        );
    }
    let journal_text = fs::read_to_string(&journal_path).expect("read journal");
    assert!(journal_text.contains("copy="), "{journal_text}");
    remove_fixture_tree(&root);
}

#[test]
fn a_file_the_game_may_rewrite_is_copied_even_when_the_strategy_links()
{
    let (root, source, _target, _backup_root, _journal_path) = setup("link-rewritable");
    fs::write(source.join("settings.ini"), vec![b';'; LINKABLE_BYTES]).fixture("write settings");
    fs::write(source.join("model.dff"), b"model").fixture("write a model");
    let plugin = stub_plugin(&root.join("plugin"), "seventh.link", &["resolve_deployment"], r#"{"action":"link"}"#);
    let custom = DeploymentExecution::for_test(
        crate::game::DeploymentStrategy::Custom("seventh-link".to_string()),
        Some(plugin),
    );
    let built_in = DeploymentExecution::for_test(crate::game::DeploymentStrategy::Link, None);
    for execution in [built_in, custom]
    {
        let action = |execution: &DeploymentExecution, name: &str| -> DeployAction {
            return execution
                .resolve_action(&root, &source, Path::new(name), Path::new(name), "mod")
                .fixture("an action");
        };
        assert_eq!(action(&execution, "model.dff"), DeployAction::Link);
        assert_eq!(action(&execution, "settings.ini"), DeployAction::Copy, "whatever its size");
        assert_eq!(action(&execution.without_links(), "model.dff"), DeployAction::Copy);
    }
    remove_fixture_tree(&root);
}

#[test]
fn custom_deployment_plugin_skip_and_invalid_actions_are_enforced()
{
    let (root, source, target, backup_root, journal_path) = setup("plugin-skip");
    fs::write(source.join("skip.txt"), b"skip").expect("write source");
    let plugin_root = root.join("plugin");
    let skip_plugin = stub_plugin(
        &plugin_root,
        "acme.strategy",
        &["resolve_deployment"],
        "{\"action\":\"skip\"}",
    );
    let mut journal = fs::File::create(&journal_path).expect("create journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_test(
            crate::game::DeploymentStrategy::Custom("acme-skip".to_string()),
            Some(skip_plugin),
        ),
    };
    apply_copy_tree_with_journal(&source, &target, &mut context).expect("strategy skip");
    drop(journal);
    assert!(!target.join("skip.txt").exists());
    let journal_text = fs::read_to_string(&journal_path).expect("read journal");
    assert!(journal_text.contains("strategy_skip=skip.txt"), "{journal_text}");

    let bad_plugin = stub_plugin(
        &root.join("bad-plugin"),
        "acme.bad",
        &["resolve_deployment"],
        "{\"action\":\"delete-everything\"}",
    );
    let journal_path = root.join("bad.journal");
    let mut journal = fs::File::create(&journal_path).expect("create journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_test(
            crate::game::DeploymentStrategy::Custom("acme-bad".to_string()),
            Some(bad_plugin),
        ),
    };
    let error = apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect_err("unknown deployment action is refused");
    assert!(
        error.to_string().contains("unknown deployment action"),
        "{error}"
    );
    remove_fixture_tree(&root);
}

/// A `VER2` archive with one entry, `old.dff`, in its second sector.
fn minimal_img() -> Vec<u8>
{
    const SECTOR_BYTES: usize = 2048;
    /// The bytes an entry has for its name.
    const NAME_BYTES: usize = 24;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"VER2");
    bytes.extend_from_slice(&1u32.to_le_bytes());
    // The entry: its first sector, its sector count, an unused field, its name.
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    assert!("old.dff".len() <= NAME_BYTES);
    bytes.extend_from_slice(b"old.dff");
    bytes.resize(SECTOR_BYTES, 0);
    bytes.extend_from_slice(b"old-data");
    bytes.resize(SECTOR_BYTES * 2, 0);
    return bytes;
}

/// Puts the mod file `old.dff` into the archive above, as the package that
/// reads `VER2` archives plans it.
const REPLACES_OLD_DFF: StubStrategy<'static> = StubStrategy::Plugin {
    needle: "old.dff",
    accepted: r#"{"action":"archive-replace","archive":"data/pack.img","entry":"old.dff",
        "edits":[{"entry":"old.dff","replaced":true}],
        "prefix_hex":"","segments":[
        {"kind":"source","offset":0,"length":2048},
        {"kind":"payload","edit":0,"offset":0,"length":11},
        {"kind":"zero","length":2037}]}"#,
    refused: r#"{"action":"copy","valid":true,"problems":[],"entries":[
        {"name":"old.dff","offset":2048,"length":2048}]}"#,
};

#[test]
fn custom_deployment_plugin_can_modify_an_archive_through_the_journal()
{
    let game = ArchiveGame::install("plugin-archive", REPLACES_OLD_DFF);
    let original = minimal_img();
    fs::write(game.pack_path(), &original).fixture("write archive");
    game.add_mod("cars", &[("old.dff", b"new-payload")]);

    let journal_path = crate::planning::run::materialize_profile_for_run(&game.root, "p").fixture("run");

    let mut expected = original.clone();
    expected.truncate(2048);
    expected.extend_from_slice(b"new-payload");
    expected.resize(original.len(), 0);
    assert_eq!(game.pack_bytes(), expected, "the replaced entry holds the mod payload");
    let journal_text = fs::read_to_string(&journal_path).fixture("read journal");
    assert!(journal_text.contains("backup="), "{journal_text}");
    assert!(journal_text.contains("copy="), "{journal_text}");
    crate::planning::rollback_journal(&journal_path, &game.root).fixture("clean the run up");
    assert_eq!(game.pack_bytes(), original, "the backed up archive is restored");
    game.remove();
}

#[test]
fn the_shipped_archive_plugin_edits_an_archive_through_the_journal()
{
    let (root, source, _target, backup_root, journal_path) = setup("shipped-archive-plugin");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the executable");
    let archive = root.join("models").join("gta3.img");
    fs::create_dir_all(archive.parent().fixture("archive parent")).fixture("create models");
    let original = minimal_img();
    fs::write(&archive, &original).fixture("write archive");
    fs::write(source.join("new.dff"), [7u8; 5000]).fixture("write payload");
    let plugin = stub_plugin(
        &root.join("plugin"),
        "acme.archive",
        &["resolve_deployment"],
        "{\"action\":\"archive-replace\",\"archive\":\"models/gta3.img\",\"entry\":\"old.dff\"}",
    );
    let shipped = crate::game::GameContext::resolve(&root).plugins_spec().cloned().fixture("the game's plugins");
    let mut journal = fs::File::create(&journal_path).fixture("create journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_test(
            crate::game::DeploymentStrategy::Custom("acme-archive".to_string()),
            Some(plugin),
        )
        .with_game_plugins(shipped),
    };
    apply_copy_tree_with_journal(&source, &root, &mut context).fixture("ask for the edit");
    assert_eq!(fs::read(&archive).fixture("read the archive"), original, "an edit waits for every file");
    apply_owed_archive_edits(&mut context).fixture("archive replace");
    drop(journal);

    let updated = fs::read(&archive).fixture("read updated archive");
    let payload = updated.windows(5000).filter(|window| return window.iter().all(|byte| return *byte == 7)).count();
    assert_eq!(payload, 1, "the archive holds the whole mod file once");
    assert_eq!(
        fs::read(backup_root.join("models").join("gta3.img")).fixture("backup archive"),
        original,
        "the original archive is backed up for rollback"
    );
    let journal_text = fs::read_to_string(&journal_path).fixture("read journal");
    assert!(journal_text.contains("backup="), "{journal_text}");
    assert!(journal_text.contains("copy="), "{journal_text}");
    remove_fixture_tree(&root);
}

#[test]
fn mods_of_one_run_that_edit_one_archive_each_keep_their_edit()
{
    // `slot.bin` of the later mod wins, and the first mod's copied file stays.
    let game = ArchiveGame::install("run-two-archive-edits", PUTS_SLOT_IN_PACK);
    game.add_mod("first", &[(SLOT_FILE, b"the first bytes!"), ("first.txt", b"first")]);
    game.add_mod("second", &[(SLOT_FILE, b"the second bytes")]);

    let journal = crate::planning::run::materialize_profile_for_run(&game.root, "p").fixture("run");

    assert_eq!(game.pack_bytes(), pack(b"the second bytes"));
    assert!(game.root.join("data").join("first.txt").is_file());
    let recorded = fs::read_to_string(&journal).fixture("read the journal");
    let lines = |record: &str| {
        return recorded.lines().filter(|line| return line.starts_with(record) && line.contains("pack.img")).count();
    };
    assert_eq!((lines("copy="), lines("archive_entry=")), (1, 2), "one rewrite for both mods: {recorded}");
    assert_eq!(game.leftovers(&game.root), Vec::<PathBuf>::new());
    crate::planning::rollback_journal(&journal, &game.root).fixture("clean the run up");
    assert_eq!(game.pack_bytes(), pack(b"the game's bytes"), "the first backup is the original");
    game.remove();
}

#[test]
fn an_archive_a_mod_brings_is_edited_without_a_backup_of_it()
{
    let game = ArchiveGame::install("run-brought-archive", PUTS_SLOT_IN_PACK);
    fs::remove_file(game.pack_path()).fixture("a game without the archive");
    game.add_mod("archive", &[("pack.img", &pack(b"the mod's bytes!"))]);
    game.add_mod("cars", &[(SLOT_FILE, b"the second bytes")]);

    let journal = crate::planning::run::materialize_profile_for_run(&game.root, "p").fixture("run");

    assert_eq!(game.pack_bytes(), pack(b"the second bytes"));
    let recorded = fs::read_to_string(&journal).fixture("read the journal");
    assert!(!recorded.contains("backup="), "nothing of the game's was replaced: {recorded}");
    crate::planning::rollback_journal(&journal, &game.root).fixture("clean the run up");
    assert!(!game.pack_path().exists(), "the mod's archive is gone again");
    game.remove();
}

#[test]
fn a_later_mod_that_brings_the_whole_archive_wins_over_edits_before_it()
{
    let game = ArchiveGame::install("run-replaced-archive", PUTS_SLOT_IN_PACK);
    game.add_mod("cars", &[(SLOT_FILE, b"the first bytes!")]);
    game.add_mod("archive", &[("pack.img", &pack(b"the mod's bytes!"))]);

    let journal = crate::planning::run::materialize_profile_for_run(&game.root, "p").fixture("run");

    assert_eq!(game.pack_bytes(), pack(b"the mod's bytes!"));
    crate::planning::rollback_journal(&journal, &game.root).fixture("clean the run up");
    assert_eq!(game.pack_bytes(), pack(b"the game's bytes"));
    game.remove();
}

#[test]
fn a_run_killed_around_an_archive_edit_rolls_back()
{
    // An edit whose hash is recorded only after its swap leaves a killed run
    // with an archive its journal calls someone else's change, and recovery
    // then refuses to restore anything.
    for (moment, left) in [("before-the-swap", b"the game's bytes"), ("after-the-swap", b"the second bytes")]
    {
        let game = ArchiveGame::install(&format!("run-killed-{moment}"), PUTS_SLOT_IN_PACK);
        game.add_mod("first", &[(SLOT_FILE, b"the first bytes!")]);
        game.add_mod("second", &[(SLOT_FILE, b"the second bytes")]);
        let journal = crate::planning::run::materialize_profile_for_run(&game.root, "p").fixture("run");
        fs::write(game.pack_path(), pack(left)).fixture("leave the archive as the killed run did");

        crate::planning::rollback_journal(&journal, &game.root).fixture(moment);

        assert_eq!(game.pack_bytes(), pack(b"the game's bytes"), "{moment}");
        game.remove();
    }
}

/// Another program that keeps the archive open stops the swap at the very
/// moment a kill would, which shows what the journal holds then.
#[cfg(windows)]
#[test]
fn an_archive_edit_is_recorded_before_the_archive_is_swapped()
{
    use std::os::windows::fs::OpenOptionsExt;
    /// Others may read the file, not replace it.
    const FILE_SHARE_READ: u32 = 1;
    let game = ArchiveGame::install("edit-recorded-first", PUTS_SLOT_IN_PACK);
    let payload = game.root.join("slot-payload.bin");
    fs::write(&payload, b"the edited bytes").fixture("write the payload");
    let folder = game.root.join(".sa-mod-manager");
    let journal_path = folder.join("held.journal");
    fs::create_dir_all(&folder).fixture("create the state folder");
    let mut journal = fs::File::create(&journal_path).fixture("create the journal");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(game.pack_path())
        .fixture("hold the archive open");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &game.root,
        backup_root: &folder.join("backups").join("held"),
        journal: &mut journal,
        deployment: DeploymentExecution::for_game(&game.root).fixture("the game's deployment"),
    };
    context.ledger.owe(OwedArchiveEdit {
        mod_id: "cars".to_string(),
        target: PathBuf::from("data/slot.bin"),
        edit: ArchiveReplacement {
            archive: game.pack_path().strip_prefix(&game.root).fixture("the archive is in the game").to_path_buf(),
            entry: "slot.bin".to_string(),
            payload,
        },
    });

    apply_owed_archive_edits(&mut context).expect_err("the archive cannot be replaced while it is held");

    drop(held);
    assert_eq!(game.pack_bytes(), pack(b"the game's bytes"));
    let recorded = fs::read_to_string(&journal_path).fixture("read the journal");
    assert!(recorded.contains("copy="), "the intended bytes are recorded: {recorded}");
    game.remove();
}

#[test]
fn custom_deployment_plugin_archive_action_rejects_escaping_paths()
{
    let (root, source, target, backup_root, journal_path) = setup("plugin-archive-escape");
    fs::write(source.join("payload.bin"), b"payload").expect("write payload");
    let plugin = stub_plugin(
        &root.join("plugin"),
        "acme.escape",
        &["resolve_deployment"],
        "{\"action\":\"archive-replace\",\"archive\":\"../escape.img\",\"entry\":\"old.dff\"}",
    );
    let mut journal = fs::File::create(&journal_path).expect("create journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_test(
            crate::game::DeploymentStrategy::Custom("acme-escape".to_string()),
            Some(plugin),
        ),
    };
    let error = apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect_err("escaping archive path is refused");
    assert!(error.to_string().contains("archive"), "{error}");
    remove_fixture_tree(&root);
}
