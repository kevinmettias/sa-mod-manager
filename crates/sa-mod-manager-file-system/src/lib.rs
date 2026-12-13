//! Atomic file-system primitives extracted for reuse by XVPE.
#![doc = include_str!("../docs/api/lib.md")]


// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

mod write;

pub use write::{
    copy_file_atomic, remove_file_retrying, replace_with_staged, write_bytes_atomic,
    write_text_atomic,
};

/// A Windows drive-qualified path begins with `X:`; MAX_PATH bounds the rest.
const DRIVE_PREFIX_CHARS: usize = 2;
const MIN_DRIVE_PATH_CHARS: usize = 3;
#[cfg(test)]
const MAX_PATH_CHARS: usize = 260;
#[cfg(test)]
const MAX_DIRECTORY_NAME_CHARS: usize = 245;
/// Win32 errors that mean a file is temporarily unusable.
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;

/// Windows file APIs stop at `MAX_PATH` unless the path carries the
/// extended-length prefix. Game environments nest mod payloads several
/// directories deep, so an ordinary 250-character destination plus the
/// staging suffix fails even though the file name itself is legal. Prefixing
/// absolute paths here keeps every atomic write inside the same namespace.
#[cfg(windows)]
fn extended_path(path: &Path) -> PathBuf
{
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    // Verbatim paths bypass Win32 separator normalization, so a path that
    // arrived with forward slashes must be normalized before prefixing.
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|unit| if unit == b'/' as u16 { b'\\' as u16 } else { unit })
        .collect();
    if wide.starts_with(&[b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16])
    {
        return PathBuf::from(OsString::from_wide(&wide));
    }
    if wide.starts_with(&[b'\\' as u16, b'\\' as u16])
    {
        let mut name = OsString::from("\\\\?\\UNC\\");
        name.push(OsString::from_wide(&wide[DRIVE_PREFIX_CHARS..]));
        return PathBuf::from(name);
    }
    let absolute_drive = wide.len() >= MIN_DRIVE_PATH_CHARS
        && wide[1] == b':' as u16
        && (wide[DRIVE_PREFIX_CHARS] == b'\\' as u16 || wide[DRIVE_PREFIX_CHARS] == b'/' as u16);
    if absolute_drive
    {
        let mut name = OsString::from("\\\\?\\");
        name.push(OsString::from_wide(&wide));
        return PathBuf::from(name);
    }
    return path.to_path_buf();
}

#[cfg(not(windows))]
fn extended_path(path: &Path) -> PathBuf
{
    return path.to_path_buf();
}


/// Clear the read-only attribute of an existing file so it can be replaced or
/// Clear the read-only attribute so the manager can replace or remove a file.
#[cfg(windows)]
#[doc = include_str!("../docs/api/clear_read_only_cfg2.md")]
pub fn clear_read_only(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return Ok(());
    };
    let mut permissions = metadata.permissions();
    if !metadata.is_file() || !permissions.readonly()
    {
        return Ok(());
    }
    // On Windows this clears only the read-only attribute.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    return fs::set_permissions(&path, permissions);
}

/// Mark an existing file read-only again.
#[doc = include_str!("../docs/api/mark_read_only.md")]
pub fn mark_read_only(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let metadata = fs::metadata(&path)?;
    let mut permissions = metadata.permissions();
    if permissions.readonly()
    {
        return Ok(());
    }
    permissions.set_readonly(true);
    return fs::set_permissions(&path, permissions);
}

/// Elsewhere a rename replaces, and an unlink removes, a read-only file as it
/// is: nothing to clear.
#[cfg(not(windows))]
#[doc = include_str!("../docs/api/clear_read_only_cfg1.md")]
pub fn clear_read_only(_path: &Path) -> io::Result<()>
{
    return Ok(());
}


#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn writes_and_replaces_without_leaving_staging_files()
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
    fn a_copy_of_a_read_only_source_stays_replaceable_and_removable()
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

    #[cfg(windows)]
    #[test]
    fn atomic_writes_clear_max_path_when_the_staging_suffix_does_not()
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
        let _ = fs::remove_dir_all(extended_path(&root));
    }
}
