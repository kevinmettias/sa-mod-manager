#[cfg(test)]
mod tests
{
    use super::*;
    use crate::{extended_path, MAX_DIRECTORY_NAME_CHARS, MAX_PATH_CHARS};

    #[test]
    fn write_text_atomic_replaces_without_leaving_staging_files()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-file-system-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("profile.json");
        write_text_atomic(&path, "{\"a\":1}").expect("the fixture directory from the line above accepts atomic writes");
        write_text_atomic(&path, "{\"a\":2}").expect("replacement write");
        assert_eq!(fs::read_to_string(&path).expect("read back"), "{\"a\":2}");
        let leftovers: Vec<_> = fs::read_dir(&root)
            .expect("the fixture directory was created above and is readable")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".staging-"))
            .collect();
        assert!(leftovers.is_empty(), "no staging file should remain");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn copy_file_atomic_and_remove_file_retrying_keep_a_read_only_copy_replaceable()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-read-only-copy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let source = root.join("source.asi");
        fs::write(&source, b"payload").expect("write source");
        let mut permissions = fs::metadata(&source).expect("the fixture source file was written above and is readable").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&source, permissions).expect("mark source read-only");
        let destination = root.join("deployed.asi");

        copy_file_atomic(&source, &destination).expect("copy a read-only source");
        assert_eq!(fs::read(&destination).expect("read copy"), b"payload");
        // The copy belongs to the caller: a later atomic replace (redeploy,
        // restore of an original) and a removal (undo) must both succeed.
        write_text_atomic(&destination, "replaced").expect("replace the copy");
        assert_eq!(fs::read_to_string(&destination).expect("read back"), "replaced");
        copy_file_atomic(&source, &destination).expect("the fixture files are readable and the destination stays writable");
        fs::remove_file(&destination).expect("remove the copy");

        let mut permissions = fs::metadata(&source).expect("the fixture source file was written above and is readable").permissions();
        // the test must clear the read-only bit it set, and clippy's lint targets production permission changes rather than fixture setup
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&source, permissions).expect("clear fixture read-only");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn write_bytes_atomic_writes_the_exact_bytes()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-staged-bytes-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let destination = root.join("payload.bin");
        write_bytes_atomic(&destination, b"first")
            .expect("the fixture directory was created above and accepts the write");
        assert_eq!(fs::read(&destination).expect("read back"), b"first");

        let staging = root.join("staging.bin");
        write_bytes_atomic(&staging, b"second").expect("write staging");
        replace_with_staged(&staging, &destination).expect("publish the staging file");
        assert_eq!(fs::read(&destination).expect("read back"), b"second");
        assert!(!staging.exists(), "the staging file is gone");

        remove_file_retrying(&destination).expect("remove the published file");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn replace_with_staged_publishes_the_staged_file_over_the_destination()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-staged-publish-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let destination = root.join("payload.bin");
        write_bytes_atomic(&destination, b"first").expect("write the destination");
        let staging = root.join("staging.bin");
        write_bytes_atomic(&staging, b"second").expect("write the staging file");
        replace_with_staged(&staging, &destination).expect("publish the staging file");
        assert_eq!(fs::read(&destination).expect("read back"), b"second");
        assert!(!staging.exists(), "the staging file is gone");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn remove_file_retrying_removes_the_published_file()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-remove-retrying-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("payload.bin");
        write_bytes_atomic(&path, b"payload").expect("write the fixture file");
        remove_file_retrying(&path).expect("remove the fixture file");
        assert!(!path.exists(), "the removed file is gone");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn write_text_atomic_and_copy_file_atomic_clear_max_path()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-long-path-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        // Keep the directory itself under MAX_PATH so the fixture can be
        // created normally; the destination plus the staging suffix crosses it.
        let filename = "config-file.ini";
        let root_len = root.as_os_str().len();
        let directory_len = MAX_DIRECTORY_NAME_CHARS - 1 - filename.len();
        let padding = directory_len.saturating_sub(root_len + 1);
        let directory = root.join("d".repeat(padding));
        fs::create_dir_all(&directory).expect("create long fixture directory");
        let destination = directory.join(filename);
        assert!(
            destination.as_os_str().len() < MAX_PATH_CHARS,
            "the destination is a legal path length"
        );
        write_text_atomic(&destination, "first").expect("write a long destination");
        assert_eq!(
            fs::read_to_string(&destination).expect("read back"),
            "first"
        );
        let source = root.join("source.bin");
        fs::write(&source, b"second").expect("write source");
        copy_file_atomic(&source, &destination).expect("copy to a long destination");
        assert_eq!(fs::read(&destination).expect("read back"), b"second");
        fs::remove_dir_all(extended_path(&root)).expect("remove the long fixture directory");
    }
}
