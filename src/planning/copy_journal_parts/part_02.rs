/// A SHA-256 digest is 64 hex characters.
const SHA256_HEX_BYTES: usize = 64;

use sha2::{Digest, Sha256};

/// Durably flush the shared journal (under its lock).
fn sync_shared_journal(journal: &SharedJournal) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.flush().with_context(|| "flush journal")?;
    guard.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

/// Flush the journal file's buffered contents through to durable storage.
///
/// On Windows this maps to `FlushFileBuffers`; the journal is opened for
/// writing so the call is permitted.
pub(super) fn sync_journal(journal: &mut fs::File) -> Result<(), AppError>
{
    journal.flush().with_context(|| "flush journal")?;
    journal.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

pub(super) fn file_hash(path: &Path) -> Result<String, AppError>
{
    return Ok(file_hashes(path)?.0);
}

/// One streaming pass yielding the journal's FNV hash and a content-addressing
/// SHA-256. The store key uses SHA-256 so a non-cryptographic FNV collision can
/// never deduplicate two different originals into one backup.
pub(super) fn file_hashes(path: &Path) -> Result<(String, String), AppError>
{
    // Stream the file through one reused fixed buffer instead of reading it all
    // into a Vec. Folding FNV chunk-by-chunk yields the same hash as folding the
    // whole file, so existing journal hashes still verify.
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    let mut sha = Sha256::new();
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("read {}", path.display()))?;
        if read == 0
        {
            break;
        }
        sha.update(&buffer[..read]);
        for &byte in &buffer[..read]
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    let mut hex = String::with_capacity(SHA256_HEX_BYTES);
    for byte in sha.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return Ok((format!("fnv64:{hash:016x}"), format!("sha256:{hex}")));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the copy journal under judgment is what these name.
    const SAMPLE_CHUNKS: usize = 3;
    const SAMPLE_TAIL_BYTES: usize = 123;
    const SAMPLE_BYTE_MODULUS: usize = 251;
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;
    const SAMPLE_ENTRY_COUNT: usize = 40;
    use crate::test_support::remove_fixture_tree;


    #[test]
    fn runtime_layer_files_are_protected_at_copy_time()
    {
        assert!(is_protected_runtime_file(Path::new("bin/dinput8.dll")));
        assert!(is_protected_runtime_file(Path::new("ScriptHookV/vorbisFile.dll")));
        assert!(is_protected_runtime_file(Path::new("GTA5.exe")));
        assert!(!is_protected_runtime_file(Path::new("NativeTrainer.asi")));
        assert!(!is_protected_runtime_file(Path::new("menyooStuff/config.xml")));

        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-guard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        assert!(matches!(
            protected_file_kind(Path::new("saves/SGTA400"), &root),
            Some(ProtectedFileKind::SaveData)
        ));
        assert!(protected_file_kind(Path::new("plugins/thing.asi"), &root).is_none());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn winner_overrides_suppress_losing_mods()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let winners = BTreeMap::from([("CLEO/shared.cs".to_string(), "winner".to_string())]);
        let dest = root.join("CLEO").join("shared.cs");
        let losing = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "loser",
        };
        assert!(!destination_winner_allows(&losing, &dest, &root));
        let winning = CopyPolicy {
            skip: &[],
            winners: Some(&winners),
            winner_provides: None,
            mod_id: "winner",
        };
        assert!(destination_winner_allows(&winning, &dest, &root));
        let unrelated = root.join("CLEO").join("other.cs");
        assert!(destination_winner_allows(&losing, &unrelated, &root));
        // When the winner's files are known, its claim decides only the files
        // it provides: one it lacks stays with the mod that has it.
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/other-file.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(
            destination_winner_allows(&known, &dest, &root),
            "a winner that does not provide the file suppresses nothing"
        );
        let provides = BTreeMap::from([(
            "winner".to_string(),
            WinnerFiles::Known(BTreeSet::from(["cleo/shared.cs".to_string()])),
        )]);
        let known = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!destination_winner_allows(&known, &dest, &root));
        // A winner whose files are only known once extracted keeps its claim;
        // one the run does not deploy (absent) decides nothing.
        let provides = BTreeMap::from([("winner".to_string(), WinnerFiles::Unlisted)]);
        let unlisted = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(!destination_winner_allows(&unlisted, &dest, &root));
        let provides = WinnerProvides::new();
        let left_out = CopyPolicy {
            winner_provides: Some(&provides),
            ..losing
        };
        assert!(destination_winner_allows(&left_out, &dest, &root));
        // Claims name every matching override; reporters and preflight use them
        // to decide the effective winner without re-implementing matching.
        assert_eq!(
            winner_claims(&winners, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        assert!(winner_claims(&winners, "data/other.cs").is_empty());
        let with_name_only = BTreeMap::from([("shared.cs".to_string(), "winner".to_string())]);
        assert_eq!(
            winner_claims(&with_name_only, "CLEO/shared.cs"),
            vec!["winner".to_string()]
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn skip_patterns_match_names_paths_and_wildcards()
    {
        let patterns = vec![
            "script.cs".to_string(),
            "CLEO/optional/*".to_string(),
            "*.ini".to_string(),
        ];
        assert!(should_skip_file(&patterns, Path::new("CLEO/script.cs")));
        assert!(should_skip_file(&patterns, Path::new("CLEO/optional/extra.cs")));
        assert!(should_skip_file(&patterns, Path::new("data/config.ini")));
        assert!(!should_skip_file(&patterns, Path::new("data/handling.cfg")));
        assert!(!should_skip_file(&patterns, Path::new("CLEO/scripts/other.cs")));
    }

    #[test]
    fn identical_originals_share_one_backup_store_copy()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-backup-dedupe-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let original = root.join("handling.cfg");
        fs::write(&original, b"same payload").expect("write fixture");
        let backup_a = root.join("backups").join("a").join("handling.cfg");
        let backup_b = root.join("backups").join("b").join("handling.cfg");
        fs::create_dir_all(backup_a.parent().expect("parent")).expect("create fixture");
        fs::create_dir_all(backup_b.parent().expect("parent")).expect("create fixture");

        let hash_a = backup_original(&original, &backup_a, &root).expect("first backup");
        let hash_b = backup_original(&original, &backup_b, &root).expect("second backup");
        assert_eq!(hash_a, hash_b);
        assert_eq!(fs::read(&backup_a).expect("read backup"), fs::read(&backup_b).expect("read backup"));
        let store_files = collect_files_recursive(&root.join(".sa-mod-manager").join("backup-store"))
            .expect("store exists");
        assert_eq!(store_files.len(), 1, "one store copy for identical content");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn file_hash_streams_large_files_without_changing_the_result()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-hash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        let path = root.join("big.img");
        // Larger than HASH_BUFFER_BYTES so hashing spans several read chunks.
        let payload_bytes: Vec<u8> = (0..(HASH_BUFFER_BYTES * SAMPLE_CHUNKS + SAMPLE_TAIL_BYTES))
            .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
            .collect();
        fs::write(&path, &payload_bytes).expect("the test fixture is created before this assertion reads it");

        assert_eq!(file_hash(&path).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(&payload_bytes));

        // An empty file hashes to the FNV offset basis, unchanged by streaming.
        let empty = root.join("empty.bin");
        fs::write(&empty, b"").expect("the test fixture is created before this assertion reads it");
        assert_eq!(file_hash(&empty).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(b""));

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    fn reference_fowler_noll_vo_hash(bytes: &[u8]) -> String
    {
        let mut hash = FNV_OFFSET_BASIS;
        for &byte in bytes
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        return format!("fnv64:{hash:016x}");
    }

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
    fn prepare_destination_dirs_creates_valid_dirs_and_rejects_escapes()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prep-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let source = root.join("source");
        fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("left.txt"), "a").expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("nested/right.txt"), "b").expect("the test fixture is created before this assertion reads it");
        let files = collect_files_recursive(&source).expect("the test fixture is created before this assertion reads it");

        // A target under the game root is created and validated.
        let target = game_root.join("modloader");
        prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &target, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    ).expect("the test fixture is created before this assertion reads it");
        assert!(target.join("nested").is_dir());

        // A target outside the game root is rejected before anything is created,
        // leaving no stray directory behind.
        let escaping = root.join("outside");
        let err = prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &escaping, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    )
            .unwrap_err()
            .to_string();
        assert!(err.contains("escapes game root"), "{err}");
        assert!(!escaping.exists(), "rejected target must not be created");

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[cfg(windows)]
    #[test]
    fn single_file_and_generated_writes_never_follow_a_junction_out_of_the_game()
    {
        // A tree copy refuses a destination that resolves outside the game
        // root. A single-file root (a root-level .asi) and a generated file
        // (patches, modloader.ini) must refuse it too: writing through a
        // junction puts the file outside the game, and rollback, which
        // re-checks containment, then refuses the journal forever.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-junction-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let outside = root.join("outside");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::create_dir_all(&outside).expect("create fixture");
        let link = game_root.join("scripts");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("run mklink");
        assert!(status.success(), "create the junction fixture");
        let source = root.join("source").join("spreadfix.asi");
        fs::create_dir_all(source.parent().expect("parent")).expect("create fixture");
        fs::write(&source, b"asi").expect("write fixture");
        let state = game_root.join(".sa-mod-manager");
        let backup_root = state.join("backups").join("tx");
        fs::create_dir_all(&backup_root).expect("create fixture");
        fs::create_dir_all(state.join("journals")).expect("create fixture");
        let mut journal =
            fs::File::create(state.join("journals").join("tx.journal")).expect("create journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        let single = apply_copy_tree_with_journal(&source, &link, &mut context)
            .expect_err("a single-file root through a junction is refused")
            .to_string();
        assert!(single.contains("escapes game root"), "{single}");
        let generated =
            apply_generated_bytes_with_journal(b"[x]\n", &link.join("generated.ini"), &mut context)
                .expect_err("a generated file through a junction is refused")
                .to_string();
        assert!(generated.contains("escapes game root"), "{generated}");
        assert_eq!(
            fs::read_dir(&outside).expect("read outside").count(),
            0,
            "nothing is written outside the game root"
        );
        drop(journal);
        fs::remove_dir(&link).expect("remove the junction itself");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn copies_a_single_file_install_root_into_the_target_directory()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-file-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("spreadfix.asi");
        let target = game_root.join("game");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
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
        fs::write(&source, b"asi")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);

        assert_eq!(
            fs::read(target.join("spreadfix.asi"))
                .expect("the test fixture is created before this assertion reads it"),
            b"asi"
        );
        let journal_text = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(journal_text.contains("new="), "{journal_text}");
        assert!(journal_text.contains("copy="), "{journal_text}");
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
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
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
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
    fn single_file_root_is_incremental_like_a_tree()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-incremental-file-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("Plugin.asi");
        let dest = game_root.join("Plugin.asi");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(source.parent().expect("source parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(journal_path.parent().expect("journal parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&source, "same")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "same")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        let first = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(!first.contains("copy="), "identical single file must not be copied: {first}");
        assert!(!first.contains("backup="), "identical single file must not be backed up: {first}");

        fs::write(&source, "changed")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);
        let second = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(second.contains("copy="), "changed single file must be copied: {second}");
        assert!(second.contains("backup="), "changed single file must be backed up: {second}");
        assert_eq!(
            fs::read_to_string(&dest)
                .expect("the test fixture is created before this assertion reads it"),
            "changed"
        );
        assert_eq!(
            fs::read_to_string(backup_root.join("Plugin.asi"))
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
}
