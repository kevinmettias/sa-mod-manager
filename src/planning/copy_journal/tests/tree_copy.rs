//! Tests for journaled tree copies, incremental skips and install-root layout.

use crate::test_support::remove_fixture_tree;
use super::*;

pub(super) const SAMPLE_ENTRY_COUNT: usize = 40;

#[test]
fn copy_tree_copies_every_file_and_journals_it()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-copytree-{}-{}",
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
    // Enough files to fan out across multiple copy workers.
    fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(journal_path.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&backup_root).expect("the test fixture is created before this assertion reads it");
    for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
    {
        // literal: allow test fixture value is the specimen under judgment
        let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
            // literal: allow test fixture value is the specimen under judgment
            format!("file-{idx:02}.txt")
        } else {
            format!("nested/file-{idx:02}.txt")
        };
        fs::write(source.join(rel), format!("payload-{idx}")).expect("the test fixture is created before this assertion reads it");
    }

    let mut journal = fs::File::create(&journal_path).expect("the test fixture is created before this assertion reads it");
    let mut context = CopyJournalContext {
        game_root: &game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::default(),
    };
    apply_copy_tree_with_journal(&source, &target, &mut context).expect("the test fixture is created before this assertion reads it");
    drop(journal);

    for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
    {
        // literal: allow test fixture value is the specimen under judgment
        let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
            // literal: allow test fixture value is the specimen under judgment
            format!("file-{idx:02}.txt")
        } else {
            format!("nested/file-{idx:02}.txt")
        };
        assert_eq!(
            fs::read_to_string(target.join(rel)).expect("the test fixture is created before this assertion reads it"),
            format!("payload-{idx}")
        );
    }
    let journal_text = fs::read_to_string(&journal_path).expect("the test fixture is created before this assertion reads it");
    assert_eq!(
        journal_text
            .lines()
            .filter(|l| l.starts_with("new="))
            .count(),
        SAMPLE_ENTRY_COUNT
    );
    assert_eq!(
        journal_text
            .lines()
            .filter(|l| l.starts_with("copy="))
            .count(),
        SAMPLE_ENTRY_COUNT
    );
    fs::remove_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn identical_destination_is_skipped_and_changed_content_is_copied()
{
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-incremental-{}-{}",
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
    fs::write(source.join("same.txt"), "same")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(target.join("same.txt"), "same")
        .expect("the test fixture is created before this assertion reads it");

    let mut journal = fs::File::create(&journal_path)
        .expect("the test fixture is created before this assertion reads it");
    let mut context = CopyJournalContext {
        game_root: &game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::default(),
    };
    apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect("the test fixture is created before this assertion reads it");
    let first = fs::read_to_string(&journal_path)
        .expect("the test fixture is created before this assertion reads it");
    assert!(!first.contains("copy="), "identical file must not be copied");
    assert!(!first.contains("backup="), "identical file must not be backed up");

    fs::write(source.join("same.txt"), "changed")
        .expect("the test fixture is created before this assertion reads it");
    apply_copy_tree_with_journal(&source, &target, &mut context)
        .expect("the test fixture is created before this assertion reads it");
    drop(journal);
    let second = fs::read_to_string(&journal_path)
        .expect("the test fixture is created before this assertion reads it");
    assert!(second.contains("copy="), "changed file must be copied");
    assert!(second.contains("backup="), "changed file must be backed up");
    assert_eq!(
        fs::read_to_string(target.join("same.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "changed"
    );
    assert_eq!(
        fs::read_to_string(backup_root.join("modloader").join("dest").join("same.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "same"
    );

    remove_fixture_tree(&game_root);
}

#[test]
fn install_root_layout_matches_folder_and_single_file_rules()
{
    let source = Path::new("C:/mods/source");
    let file = Path::new("C:/mods/source/scripts/a.cs");
    let folder_relative = install_root_relative(file, source, RootShape::Tree);
    assert_eq!(
        folder_relative.to_string_lossy().replace('\\', "/"),
        "scripts/a.cs"
    );
    let folder_destination = install_root_destination(file, source, Path::new("C:/game"), RootShape::Tree);
    assert_eq!(
        folder_destination
            .to_string_lossy()
            .replace('\\', "/"),
        "C:/game/scripts/a.cs"
    );

    let single = Path::new("C:/mods/source/Plugin.asi");
    assert_eq!(
        install_root_relative(single, single, RootShape::SingleFile),
        PathBuf::from("Plugin.asi")
    );
    let single_destination =
        install_root_destination(single, single, Path::new("C:/game"), RootShape::SingleFile);
    assert_eq!(
        single_destination
            .to_string_lossy()
            .replace('\\', "/"),
        "C:/game/Plugin.asi"
    );
}
