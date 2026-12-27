//! Tests that originals are backed up once, deduplicated, and restored with their read-only attribute.

use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn identical_originals_share_one_backup_store_copy()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-backup-dedupe-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let original = root.join("handling.cfg");
    fs::write(&original, b"same payload").fixture("write fixture");
    let backup_a = root.join("backups").join("a").join("handling.cfg");
    let backup_b = root.join("backups").join("b").join("handling.cfg");
    fs::create_dir_all(backup_a.parent().fixture("parent")).fixture("create fixture");
    fs::create_dir_all(backup_b.parent().fixture("parent")).fixture("create fixture");

    let hash_a = backup_original(&original, &backup_a, &root).fixture("first backup");
    let hash_b = backup_original(&original, &backup_b, &root).fixture("second backup");
    assert_eq!(hash_a, hash_b);
    assert_eq!(fs::read(&backup_a).fixture("read backup"), fs::read(&backup_b).fixture("read backup"));
    let store_files = collect_files_recursive(&root.join(".sa-mod-manager").join("backup-store"))
        .fixture("store exists");
    assert_eq!(store_files.len(), 1, "one store copy for identical content");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn repeated_copy_to_one_destination_backs_up_only_the_original()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-backup-once-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let source = game_root.join("source");
    let target = game_root.join("modloader").join("dest");
    let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
    let journal_path = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx.journal");
    fs::create_dir_all(&source)
        .expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&target)
        .expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&backup_root)
        .expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(
        journal_path
            .parent()
            .expect("the test fixture is created before this assertion reads it"),
    )
    .expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("shared.txt"), "first")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(target.join("shared.txt"), "original")
        .expect("the test fixture is created before this assertion reads it");

    let mut journal = fs::File::create(&journal_path)
        .expect("the test fixture is created before this assertion reads it");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_generated_files(),
    };
    apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("shared.txt"), "second")
        .expect("the test fixture is created before this assertion reads it");
    apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect("the test fixture is created before this assertion reads it");
    drop(journal);

    let journal_text = fs::read_to_string(&journal_path)
        .expect("the test fixture is created before this assertion reads it");
    assert_eq!(
        journal_text
            .lines()
            .filter(|line| line.starts_with("backup="))
            .count(),
        1
    );
    let backup = backup_root.join("modloader").join("dest").join("shared.txt");
    assert_eq!(
        fs::read_to_string(&backup)
            .expect("the test fixture is created before this assertion reads it"),
        "original"
    );
    assert_eq!(
        fs::read_to_string(target.join("shared.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "second"
    );
    fs::remove_dir_all(&game_root)
        .expect("the test fixture is created before this assertion reads it");
}

/// Fixture folders under the temporary game root: the mod's data source,
/// the game's data folder and the transaction backup folder.
pub(super) const SAMPLE_ROLLBACK_DATA_DIRECTORIES: [&str; 3] =
    ["source/data", "data", ".sa-mod-manager/backups/tx"];

#[test]
fn a_read_only_game_file_is_read_only_again_after_rollback()
{
    // A player marks a config read-only so the game cannot rewrite their
    // settings. A run cleared the attribute to replace the file, and the
    // rollback restored the bytes but not the attribute: after one run
    // and its cleanup the game could overwrite the settings again.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-read-only-restored-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let source = game_root.join("source").join("data");
    let target = game_root.join("data");
    let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
    let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
    for relative in SAMPLE_ROLLBACK_DATA_DIRECTORIES
    {
        fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
    }
    fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
    fs::write(source.join("gta_sa.set"), "modded").fixture("write the mod's file");
    fs::write(source.join("other.cfg"), "modded").fixture("write the mod's other file");
    let dest = target.join("gta_sa.set");
    fs::write(&dest, "vanilla").fixture("write the original");
    fs::write(target.join("other.cfg"), "vanilla").fixture("write a writable original");
    let mut permissions = fs::metadata(&dest).fixture("stat the original").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&dest, permissions).fixture("mark the original read-only");
    fs::write(&journal_path, "version=1\n").fixture("start the journal");
    let mut journal = fs::OpenOptions::new()
        .append(true)
        .open(&journal_path)
        .fixture("open the journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_generated_files(),
    };
    apply_copy_tree_with_journal(&source, &target, &mut context).fixture("deploy over the read-only file");
    drop(journal);

    crate::planning::rollback_journal(&journal_path, &game_root).fixture("roll back");

    assert_eq!(fs::read_to_string(&dest).fixture("read the restored file"), "vanilla");
    let is_read_only = |path: &Path| fs::metadata(path).fixture("stat").permissions().readonly();
    assert!(is_read_only(&dest), "the original's read-only attribute is restored");
    assert!(!is_read_only(&target.join("other.cfg")), "a writable original stays writable");
    sa_mod_manager_file_system::clear_read_only(&dest).fixture("let the fixture go");
    remove_fixture_tree(&game_root);
}
