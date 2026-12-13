/// Fixture write-counts: the rollback prefix under judgment is what these name.
const TOTAL_FILES: u32 = 4;
const PARTIAL_THREE: u32 = 3;
const PARTIAL_TWO: u32 = 2;
    use super::{RollbackOptions, file_hash, rollback_journal, rollback_journal_with_options};
    use crate::prelude::*;

    #[test]
    fn rollback_restores_overwritten_file_from_backup()
    {
        let game_root = test_root("rollback_restore_overwrite");
        let dest = game_root.join("data").join("handling.cfg");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("handling.cfg");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&game_root.join("source").join("handling.cfg"), &dest),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "vanilla");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_treats_case_variant_writes_as_one_destination()
    {
        // Two mods wrote the same game file under different spellings
        // (`readme.txt`, `ReadMe.txt`). The transaction created it, so the
        // later write's "backup" is intermediate state and rollback must
        // delete the file, not resurrect it.
        let game_root = test_root("rollback_case_variant_new");
        let lower = game_root.join("readme.txt");
        let upper = game_root.join("ReadMe.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("ReadMe.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&lower, "second");
        write_file(&backup, "first");
        write_journal(
            &journal,
            &[
                new_line(&lower),
                copy_line(&game_root.join("source").join("readme.txt"), &lower),
                backup_line(&upper, &backup),
                copy_line(&game_root.join("source").join("ReadMe.txt"), &upper),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(
            !lower.exists(),
            "a file the transaction created is removed regardless of spelling"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[cfg(windows)]
    #[test]
    fn rollback_treats_non_ascii_case_variants_as_one_destination()
    {
        // NTFS folds `Ä`/`ä` (and Cyrillic, Greek...) as one name, as it does
        // ASCII. Two spellings must be one rollback identity, or the first
        // spelling's stale hash is compared against the file and rollback
        // refuses with a false conflict.
        let game_root = test_root("rollback_case_variant_unicode");
        let upper = game_root.join("Äpfel.txt");
        let lower = game_root.join("äpfel.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("äpfel.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&upper, "first");
        let first_copy = copy_line(&game_root.join("source").join("Äpfel.txt"), &upper);
        write_file(&backup, "first");
        write_file(&lower, "second");
        write_journal(
            &journal,
            &[
                new_line(&upper),
                first_copy,
                backup_line(&lower, &backup),
                copy_line(&game_root.join("source").join("äpfel.txt"), &lower),
            ],
        );

        rollback_journal(&journal, &game_root).expect("one file under two spellings rolls back");

        assert!(!upper.exists(), "the file the transaction created is removed");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn rollback_restores_the_original_after_case_variant_rewrites()
    {
        let game_root = test_root("rollback_case_variant_backup");
        let lower = game_root.join("settings.ini");
        let upper = game_root.join("Settings.ini");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("settings.ini");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&lower, "second");
        write_file(&backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&lower, &backup),
                copy_line(&game_root.join("source").join("a.ini"), &lower),
                backup_line(&upper, &backup),
                copy_line(&game_root.join("source").join("b.ini"), &upper),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert_eq!(
            fs::read_to_string(&lower).expect("the test fixture is created before this assertion reads it"),
            "vanilla"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_removes_nested_new_file_and_empty_parent_dirs()
    {
        let game_root = test_root("rollback_nested_new");
        let dest = game_root
            .join("modloader")
            .join("test_mod")
            .join("deep")
            .join("folder")
            .join("file.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "payload");
        write_journal(
            &journal,
            &[
                new_line(&dest),
                copy_line(&game_root.join("source").join("file.txt"), &dest),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(!dest.exists());
        assert!(!game_root.join("modloader").join("test_mod").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_fails_loudly_when_backup_is_missing_without_mutating()
    {
        let game_root = test_root("rollback_missing_backup");
        let dest = game_root.join("data").join("foo.dat");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(backup.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
        write_file(&dest, "modded");
        write_journal(
            &journal,
            &[
                format!(
                    "backup={}|{}|fnv64:0000000000000000",
                    escape_value(&dest.display().to_string()),
                    escape_value(&backup.display().to_string())
                ),
                copy_line(&game_root.join("source").join("foo.dat"), &dest),
            ],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("missing backup"));
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_detects_direct_overwrite_conflict_before_restore()
    {
        let game_root = test_root("rollback_conflict");
        let dest = game_root.join("data").join("foo.dat");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        let copied_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "changed by later mod").expect("the test fixture is created before this assertion reads it");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source")
                            .join("foo.dat")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    copied_hash
                ),
            ],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("rollback conflict"));
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "changed by later mod");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_removes_file_created_then_overwritten_in_same_transaction()
    {
        let game_root = test_root("rollback_new_then_overwrite");
        let dest = game_root
            .join("modloader")
            .join("test_mod")
            .join("file.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("test_mod")
            .join("file.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "first mod version");
        write_file(&backup, "first mod version");
        let first_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "second mod version").expect("the test fixture is created before this assertion reads it");
        let second_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        write_journal(
            &journal,
            &[
                new_line(&dest),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source-one")
                            .join("file.txt")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    first_hash
                ),
                backup_line(&dest, &backup),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source-two")
                            .join("file.txt")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    second_hash
                ),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(!dest.exists());
        assert!(!game_root.join("modloader").join("test_mod").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_torn_final_journal_record_does_not_block_recovery()
    {
        // A kill or power loss while a record is written leaves the journal's
        // last line unterminated. Every destructive step happens only after
        // its backup=/new= record is synced, so a torn final record never
        // stands for an unrecorded change; it must not make the transaction
        // permanently unrecoverable.
        let game_root = test_root("rollback_torn_copy");
        let state = game_root.join(".sa-mod-manager");
        let first = game_root.join("data").join("first.dat");
        let backup = state.join("backups").join("tx").join("data").join("first.dat");
        write_file(&backup, "original");
        write_file(&first, "modded");
        let second = game_root.join("data").join("second.dat");
        write_file(&second, "new");
        let source = game_root.join("source");
        let journal = state.join("journals").join("tx.journal");
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        for line in torn_journal_lines(&first, &second, &backup, &source)
        {
            text.push_str(&line);
            text.push('\n');
        }
        // The copy record for `second` was cut off after its second field.
        text.push_str(&format!(
            "copy={}|{}",
            escape_value(&source.join("second.dat").display().to_string()),
            escape_value(&second.display().to_string())
        ));
        write_file(&journal, &text);

        rollback_journal(&journal, &game_root).expect("recover past a torn final record");

        assert_eq!(fs::read_to_string(&first).expect("read restored"), "original");
        assert!(!second.exists(), "the recorded new file is removed");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

/// How many journal lines the fixture writes before it tears the next one.
const TORN_JOURNAL_LINE_COUNT: usize = 3;

/// The three journal lines the fixture writes before it tears the fourth.
fn torn_journal_lines(
    first: &Path,
    second: &Path,
    backup: &Path,
    source: &Path,
) -> [String; TORN_JOURNAL_LINE_COUNT]
{
    return [
        backup_line(first, backup),
        copy_line(&source.join("first.dat"), first),
        new_line(second),
    ];
}

    #[test]
    fn a_torn_final_record_is_never_acted_on()
    {
        // A torn `new=` path can be a prefix naming a different, existing
        // file (`data/gta` from `data/gta.dat`). Acting on it would delete a
        // file the transaction never created.
        let game_root = test_root("rollback_torn_new");
        let state = game_root.join(".sa-mod-manager");
        let unrelated = game_root.join("data").join("gta");
        write_file(&unrelated, "user file");
        let journal = state.join("journals").join("tx.journal");
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        text.push_str(&format!("new={}", escape_value(&unrelated.display().to_string())));
        write_file(&journal, &text);

        rollback_journal(&journal, &game_root).expect("an interrupted record is ignored");

        assert_eq!(
            fs::read_to_string(&unrelated).expect("the unrelated file survives"),
            "user file"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn malformed_journal_entry_aborts_rollback_loudly()
    {
        let game_root = test_root("rollback_malformed");
        let dest = game_root.join("data").join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        // A truncated `backup=` line (only one field) must fail the whole rollback
        // rather than being silently skipped into a partial restore.
        write_journal(
            &journal,
            &[format!(
                "backup={}",
                escape_value(&dest.display().to_string())
            )],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("corrupt"), "{err}");
        assert!(err.contains("backup"), "{err}");
        // Nothing was mutated: the destructive restore never ran.
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
