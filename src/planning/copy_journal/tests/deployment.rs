//! Tests for deployment strategies: hardlink materialization and
//! package-contributed plugin actions, including archive modification.

use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};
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

#[cfg(feature = "game-support")]
fn minimal_img() -> Vec<u8>
{
    const SECTOR_BYTES: usize = 2048;
    const ENTRY_BYTES: usize = 32;
    let mut bytes = vec![0u8; SECTOR_BYTES * 2];
    bytes[..4].copy_from_slice(b"VER2");
    bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
    let entry = 8;
    bytes[entry..entry + 4].copy_from_slice(&1u32.to_le_bytes());
    bytes[entry + 4..entry + 6].copy_from_slice(&1u16.to_le_bytes());
    bytes[entry + 6..entry + 8].copy_from_slice(&0u16.to_le_bytes());
    bytes[entry + 8..entry + 8 + "old.dff".len()].copy_from_slice(b"old.dff");
    assert!(ENTRY_BYTES >= 8 + "old.dff".len());
    bytes[SECTOR_BYTES..SECTOR_BYTES + 8].copy_from_slice(b"old-data");
    return bytes;
}

#[cfg(feature = "game-support")]
#[test]
fn custom_deployment_plugin_can_modify_an_archive_through_the_journal()
{
    let (root, source, _target, backup_root, journal_path) = setup("plugin-archive");
    let archive = root.join("models").join("gta3.img");
    fs::create_dir_all(archive.parent().expect("archive parent")).expect("create models");
    let original = minimal_img();
    fs::write(&archive, &original).expect("write archive");
    fs::write(source.join("new.dff"), b"new-payload").expect("write payload");
    let plugin = stub_plugin(
        &root.join("plugin"),
        "acme.archive",
        &["resolve_deployment"],
        "{\"action\":\"archive-replace\",\"archive\":\"models/gta3.img\",\"entry\":\"old.dff\"}",
    );
    let mut journal = fs::File::create(&journal_path).expect("create journal");
    let mut context = CopyJournalContext {
        game_root: &root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_test(
            crate::game::DeploymentStrategy::Custom("acme-archive".to_string()),
            Some(plugin),
        ),
    };
    apply_copy_tree_with_journal(&source, &root, &mut context).expect("archive replace");
    drop(journal);
    let updated = fs::read(&archive).expect("read updated archive");
    assert_ne!(updated, original);
    assert!(
        updated.windows(b"new-payload".len()).any(|window| window == b"new-payload"),
        "the replaced entry holds the mod payload"
    );
    assert_eq!(
        fs::read(backup_root.join("models").join("gta3.img")).expect("backup archive"),
        original,
        "the original archive is backed up for rollback"
    );
    let journal_text = fs::read_to_string(&journal_path).expect("read journal");
    assert!(journal_text.contains("backup="), "{journal_text}");
    assert!(journal_text.contains("copy="), "{journal_text}");
    remove_fixture_tree(&root);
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
