
pub(crate) fn prune_versions(
    game_root: &Path,
    keep: usize,
    dry_run: DryRun,
) -> Result<(usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let library = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library) else {
        return Ok((0, 0));
    };
    let mut removed = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten()
    {
        let index_path = entry.path().join("versions").join("index.json");
        if !index_path.is_file()
        {
            continue;
        }
        let mod_id = entry.file_name().to_string_lossy().to_string();
        let mut index = read_index(game_root, &mod_id)?;
        let versions = versions_root(game_root, &mod_id);
        // A crash between moving a version directory to trash and rewriting
        // the index leaves an entry whose source is gone. Reconcile first, so
        // the listed history never promises a rollback target that cannot be
        // restored.
        let recorded = index.entries.len();
        index
            .entries
            .retain(|entry| versions.join(&entry.key).is_dir());
        if index.entries.len() != recorded
        {
            log_warn!(
                "dropped {} version index entr(ies) whose directory is gone for {mod_id}",
                recorded - index.entries.len()
            );
            write_index(game_root, &index)?;
        }
        // Directories with no index entry are captures interrupted before the
        // index update. Keep fresh ones for a live writer; trash old ones.
        let indexed: BTreeSet<String> = index
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect();
        let orphan_dirs = orphan_version_dirs(&versions, &indexed);
        for path in &orphan_dirs
        {
            bytes += tree_bytes(path);
        }
        if dry_run
        {
            removed += orphan_dirs.len();
        }
        else
        {
            for path in orphan_dirs
            {
                super::trash::move_paths_to_trash(
                    game_root,
                    "update-version",
                    &[path],
                )?;
                removed += 1;
            }
        }
        let protected = protected_captured_keys(game_root, &mod_id);
        index.entries.sort_by_key(|entry| entry.captured_unix);
        let removable: Vec<&ModVersionEntry> = index
            .entries
            .iter()
            .filter(|entry| !protected.contains(&entry.key))
            .collect();
        let remove_count = removable.len().saturating_sub(keep);
        if remove_count == 0
        {
            continue;
        }
        if dry_run
        {
            bytes += dry_run_removed_bytes(&versions, &removable[..remove_count]);
            removed += remove_count;
            continue;
        }
        let remove_keys: Vec<String> = removable
            .iter()
            .take(remove_count)
            .map(|entry| entry.key.clone())
            .collect();
        for key in remove_keys
        {
            remove_version_entry(
                game_root,
                VersionTarget {
                    versions: &versions,
                    key: &key,
                },
                &mut index,
                &mut bytes,
            )?;
            removed += 1;
        }
    }
    return Ok((removed, bytes));
}

/// Version directories the index no longer names and that have gone stale.
fn orphan_version_dirs(versions: &Path, indexed: &BTreeSet<String>) -> Vec<PathBuf>
{
    let Ok(entries) = fs::read_dir(versions) else {
        return Vec::new();
    };
    let mut orphans = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let key = entry.file_name().to_string_lossy().to_string();
        if indexed.contains(&key) || !is_tree_stale(&path, ORPHAN_AGE)
        {
            continue;
        }
        orphans.push(path);
    }
    return orphans;
}

/// The version store and key a removal targets.
struct VersionTarget<'a>
{
    versions: &'a Path,
    key: &'a str,
}

/// The bytes a dry-run prune would free for the given entries.
fn dry_run_removed_bytes(versions: &Path, entries: &[&ModVersionEntry]) -> u64
{
    let mut bytes = 0u64;
    for entry in entries
    {
        let directory = versions.join(&entry.key);
        if directory.exists()
        {
            bytes += directory_bytes(&directory);
        }
    }
    return bytes;
}

/// Trash one version directory and drop it from the index.
fn remove_version_entry(
    game_root: &Path,
    target: VersionTarget<'_>,
    index: &mut ModVersionIndex,
    bytes: &mut u64,
) -> Result<(), AppError>
{
    let VersionTarget { versions, key } = target;
    let directory = versions.join(key);
    if directory.exists()
    {
        *bytes += directory_bytes(&directory);
        super::trash::move_paths_to_trash(game_root, "update-version", &[directory])?;
    }
    // Persist each removal: an interruption then loses at most the one entry,
    // and the reconcile above finishes it on the next run.
    index.entries.retain(|entry| entry.key != key);
    write_index(game_root, index)?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the retained versions under judgment are what these name.
    const SAMPLE_VERSION_COUNT: usize = 2;
    const SAMPLE_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
    const SAMPLE_BYTE_MODULUS: usize = 251;
    const SAMPLE_AGE_SECS: u64 = 2 * 24 * 60 * 60;
    const SAMPLE_KEEP: usize = 10;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn captures_and_restores_a_version()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-import")
            .fixture("capture")
            .fixture("entry");
        assert_eq!(captured.release_version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(captured.files, 1);
        fs::write(
            library_root(&root, "m").join("source").join("data").join("a.dat"),
            b"two",
        )
        .fixture("edit current");
        let report = restore_mod_version(&root, "m", &captured.key).fixture("restore");
        assert_eq!(report.restored_key, captured.key);
        assert!(report.captured_current.is_some());
        assert_eq!(
            fs::read_to_string(
                library_root(&root, "m")
                    .join("source")
                    .join("data")
                    .join("a.dat")
            )
            .fixture("read restored"),
            "one"
        );
        let config = read_mod_config_json(
            &state_directory(&root).join("mods").join("m").join("mod.json"),
        )
        .fixture("read config");
        assert_eq!(config.release_version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        let versions = list_mod_versions(&root, "m").fixture("list");
        assert!(versions.len() >= SAMPLE_VERSION_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restoring_a_version_keeps_the_users_later_decisions()
    {
        // A rollback restores the captured package (source, roots, release
        // version) but replaced mod.json wholesale, dropping decisions made
        // since: an approved review blocked again, a confirmed update source
        // vanished from update checks. Import keeps these; so must a rollback.
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-import")
            .fixture("capture")
            .fixture("entry");
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        let mut current: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read")).fixture("parse");
        current["review"] = serde_json::json!("approved");
        current["update_source"] = serde_json::json!({"kind": "manual", "confirmed": true});
        current["release_version"] = serde_json::json!("2.0");
        fs::write(&config_path, current.to_string()).fixture("write later decisions");

        restore_mod_version(&root, "m", &captured.key).fixture("restore");

        let restored: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read")).fixture("parse");
        assert_eq!(restored["release_version"], "1.0", "the captured version comes back"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(restored["review"], "approved", "the approval made since is kept");
        assert_eq!(
            restored["update_source"]["kind"], "manual",
            "the update source confirmed since is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn captured_and_restored_files_are_independent_of_live_writes()
    {
        let root = fixture();
        let live = library_root(&root, "m")
            .join("source")
            .join("data")
            .join("big.bin");
        // Large enough that the old clone path would have hardlinked the live
        // source into the captured version.
        let payload: Vec<u8> = (0..SAMPLE_PAYLOAD_BYTES)
            .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
            .collect();
        fs::write(&live, &payload).fixture("write big source");
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let version_file = versions_root(&root, "m")
            .join(&captured.key)
            .join("source")
            .join("data")
            .join("big.bin");
        assert_eq!(fs::read(&version_file).fixture("read version"), payload);

        // An in-place edit of the live source must not rewrite history.
        fs::write(&live, b"edited live").fixture("edit live");
        assert_eq!(
            fs::read(&version_file).fixture("read version after live edit"),
            payload
        );

        // Restoring must also leave the live copy independent: a later write to
        // it must not reach the captured version through a shared inode.
        restore_mod_version(&root, "m", &captured.key).fixture("restore");
        assert_eq!(fs::read(&live).fixture("read restored"), payload);
        fs::write(&live, b"edited after restore").fixture("edit restored");
        assert_eq!(
            fs::read(&version_file).fixture("read version after restore edit"),
            payload
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pruning_trashes_an_old_orphan_snapshot_directory()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let versions = versions_root(&root, "m");
        let orphan = versions.join("orphan-capture");
        fs::create_dir_all(orphan.join("source")).fixture("orphan dir");
        let file = orphan.join("source").join("partial.bin");
        fs::write(&file, b"partial").fixture("orphan file");
        fs::File::options()
            .write(true)
            .open(&file)
            .fixture("open orphan")
            .set_modified(
                std::time::SystemTime::now()
                    - std::time::Duration::from_secs(SAMPLE_AGE_SECS),
            )
            .fixture("age orphan");
        let (removed, _bytes) = prune_versions(&root, SAMPLE_KEEP, DryRun::Apply).fixture("prune");
        assert_eq!(removed, 1, "the orphan is removed");
        assert!(!orphan.exists());
        assert!(
            versions.join(&captured.key).join("source").is_dir(),
            "the indexed version is kept"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pruning_reconciles_a_version_whose_directory_is_gone()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        // An interrupted prune moved the directory but did not rewrite the
        // index; the entry must not survive as an unrestorable promise.
        let directory = versions_root(&root, "m").join(&captured.key);
        fs::rename(&directory, root.join("moved-version")).fixture("simulate move");
        let (removed, _bytes) = prune_versions(&root, SAMPLE_KEEP, DryRun::Apply).fixture("prune");
        assert_eq!(removed, 0, "nothing is above the retention count");
        let versions = list_mod_versions(&root, "m").fixture("list");
        assert!(
            versions.iter().all(|entry| entry.key != captured.key),
            "the index no longer names a missing version"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_damaged_snapshot_refuses_the_rollback_and_leaves_live_untouched()
    {
        let root = fixture();
        let captured = capture_current_version(&root, "m", "pre-update")
            .fixture("capture")
            .fixture("entry");
        let live = library_root(&root, "m").join("source").join("data").join("a.dat");
        fs::write(&live, b"current work").fixture("edit live");
        let version_file = versions_root(&root, "m")
            .join(&captured.key)
            .join("source")
            .join("data")
            .join("a.dat");
        fs::write(&version_file, b"damaged").fixture("damage snapshot");
        let error = restore_mod_version(&root, "m", &captured.key)
            .expect_err("a damaged snapshot must not be restored");
        assert!(format!("{error}").contains("is damaged"), "{error}");
        assert_eq!(
            fs::read(&live).fixture("read live"),
            b"current work",
            "the live source is unchanged when the snapshot fails verification"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn captured_version_keys_include_release_and_tree_hash()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-key-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let library = library_root(&root, "m");
        fs::create_dir_all(library.join("source")).fixture("source");
        fs::write(library.join("source").join("file.asi"), b"x").fixture("file");
        fs::write(
            library.join("import.json"),
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:abcdef0123456789"}"#,
        )
        .fixture("manifest");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("mods");
        fs::write(
            &config,
            r#"{"version":1,"id":"m","package":"x","enabled":true,"release_version":"1.2.0"}"#,
        )
        .fixture("config");
        let entry = capture_current_version(&root, "m", "test")
            .fixture("capture")
            .fixture("entry");
        assert!(
            entry.key.starts_with("1.2.0-abcdef01-"),
            "key was {}",
            entry.key
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_first_import_has_nothing_to_capture()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-empty-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        assert!(capture_current_version(&root, "missing", "pre-import")
            .fixture("capture")
            .is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-history-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let library = library_root(&root, "m");
        fs::create_dir_all(library.join("source").join("data")).fixture("create source");
        fs::write(library.join("source").join("data").join("a.dat"), b"one")
            .fixture("write source");
        fs::write(
            library.join("import.json"),
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":3,"source_tree_sha256":"sha256:aaa"}"#,
        )
        .fixture("write import");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("create config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.0"}"#,
        )
        .fixture("write config");
        return root;
    }
}
