// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the written bytes under judgment are what these name.
#[cfg(test)]
const SAMPLE_NON_ASCII: u8 = 0xE7;

/// Write `text` to `path` via a sibling staging file, fsync, then an atomic
/// replace. A crash leaves either the old file or the new one, never a
/// truncated control file (profile, mod config, import manifest). The
/// primitive lives in the extracted `sa-mod-manager-file-system` crate; this
/// wrapper adds the manager's error context.
pub(crate) fn write_text_atomic(path: &Path, text: &str) -> Result<(), AppError>
{
    return sa_mod_manager_file_system::write_text_atomic(path, text)
        .with_context(|| format!("write {}", path.display()));
}

/// Byte-level form of [`write_text_atomic`] for content that is not UTF-8:
/// legacy Windows code-page configs and presets written back in the encoding
/// they were read in.
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError>
{
    return sa_mod_manager_file_system::write_bytes_atomic(path, bytes)
        .with_context(|| format!("write {}", path.display()));
}

/// Copy `source` over `destination` through a sibling staging file, fsync, then
/// an atomic replace. User data (a save, a restored original file) is never
/// left truncated if the process or the machine dies mid-copy.
pub(crate) fn copy_file_atomic(source: &Path, destination: &Path) -> Result<(), AppError>
{
    return sa_mod_manager_file_system::copy_file_atomic(source, destination).with_context(|| {
        format!(
            "copy {} to {}",
            source.display(),
            destination.display()
        )
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn writes_non_utf8_bytes_unchanged()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-atomic-bytes-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("enbseries.ini");
        // 0xE7 is "ç" in Windows-1252 and invalid on its own as UTF-8.
        let bytes = [b'[', b'a', b']', b'\r', b'\n', b'k', b'=', SAMPLE_NON_ASCII];
        write_bytes_atomic(&path, &bytes).fixture("write bytes");
        assert_eq!(fs::read(&path).fixture("read back"), bytes);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_failed_copy_leaves_the_destination_and_no_staging_file()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-atomic-copy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let destination = root.join("save.sav");
        fs::write(&destination, b"live").fixture("write fixture");
        let error = copy_file_atomic(&root.join("missing.sav"), &destination)
            .expect_err("a missing source fails");
        assert!(error.to_string().contains("copy"), "{error}");
        assert_eq!(
            fs::read(&destination).fixture("read destination"),
            b"live",
            "the live file is untouched"
        );
        let leftovers: Vec<_> = fs::read_dir(&root)
            .fixture("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".staging-"))
            .collect();
        assert!(leftovers.is_empty(), "no staging file should remain");

        let source = root.join("snapshot.sav");
        fs::write(&source, b"snapshot").fixture("write fixture");
        copy_file_atomic(&source, &destination).fixture("copy snapshot");
        assert_eq!(fs::read(&destination).fixture("read back"), b"snapshot");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn writes_and_replaces_atomically()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-atomic-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("profile.json");
        write_text_atomic(&path, "{\"a\":1}").fixture("first write");
        write_text_atomic(&path, "{\"a\":2}").fixture("replacement write");
        assert_eq!(fs::read_to_string(&path).fixture("read back"), "{\"a\":2}");
        let leftovers: Vec<_> = fs::read_dir(&root)
            .fixture("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".staging-"))
            .collect();
        assert!(leftovers.is_empty(), "no staging file should remain");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
