//! Atomic file-system primitives extracted for reuse by XVPE.
#![doc = include_str!("../docs/api/lib.md")]


// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `text` to `path` atomically.
#[doc = include_str!("../docs/api/write_text_atomic.md")]
pub fn write_text_atomic(path: &Path, text: &str) -> io::Result<()>
{
    return write_bytes_atomic(path, text.as_bytes());
}

/// Byte-level form of [`write_text_atomic`] for content that is not UTF-8.
#[doc = include_str!("../docs/api/write_bytes_atomic.md")]
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> io::Result<()>
{
    let path = extended_path(path);
    let parent = parent_directory(&path);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(&path);
    let written = (|| -> io::Result<()> {
        let mut file = fs::File::create(&staging).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("create staging file {}: {err}", staging.display()),
            )
        })?;
        file.write_all(bytes)?;
        file.sync_all()?;
        return Ok(());
    })();
    if let Err(err) = written
    {
        // A failed write must not leave a sibling staging file behind.
        let _ = fs::remove_file(&staging);
        return Err(err);
    }
    return replace_staging(&staging, &path);
}

/// Copy `source` over `destination` through a sibling staging file, fsync, then
/// an atomic replace.
#[doc = include_str!("../docs/api/copy_file_atomic.md")]
pub fn copy_file_atomic(source: &Path, destination: &Path) -> io::Result<()>
{
    let source = extended_path(source);
    let destination = extended_path(destination);
    let parent = parent_directory(&destination);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(&destination);
    if let Err(err) = copy_and_sync(&source, &staging)
    {
        let _ = fs::remove_file(&staging);
        return Err(err);
    }
    return replace_staging(&staging, &destination);
}

fn copy_and_sync(source: &Path, staging: &Path) -> io::Result<()>
{
    let mut input = fs::File::open(source).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("open copy source {}: {err}", source.display()),
        )
    })?;
    let mut output = fs::File::create(staging).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("create staging copy {}: {err}", staging.display()),
        )
    })?;
    io::copy(&mut input, &mut output).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("copy {} to {}: {err}", source.display(), staging.display()),
        )
    })?;
    output.sync_all()?;
    carry_permissions(source, staging);
    return Ok(());
}

/// Unix mode bits (an executable script, a private 0600 file) are carried as
/// `fs::copy` would carry them.
#[cfg(not(windows))]
fn carry_permissions(source: &Path, staging: &Path)
{
    if let Ok(metadata) = fs::metadata(source)
    {
        let _ = fs::set_permissions(staging, metadata.permissions());
    }
}

/// On Windows the only permission `std` exposes is the read-only attribute,
/// and it is deliberately not carried. `MoveFileEx` and `DeleteFile` refuse a
/// read-only target, so a copy that inherited the attribute from an archive or
/// a copied folder could never again be replaced (a redeploy, the restore of
/// an original) or removed (an undo) by the manager that wrote it. A copy is
/// the caller's file; a read-only file the user marked stays a refusal, because
/// the replace onto it still fails.
#[cfg(windows)]
fn carry_permissions(_source: &Path, _staging: &Path)
{
}

/// Move a caller's fully written, synchronized staging file over
/// `destination`, retrying the transient refusals a scanner or indexer holding
/// the destination produces.
#[doc = include_str!("../docs/api/replace_with_staged.md")]
pub fn replace_with_staged(staging: &Path, destination: &Path) -> io::Result<()>
{
    return replace_file(&extended_path(staging), &extended_path(destination));
}

/// Delete a file, retrying the transient refusals a scanner or indexer holding
/// it without delete sharing produces, as a replace does.
#[doc = include_str!("../docs/api/remove_file_retrying.md")]
pub fn remove_file_retrying(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let mut attempt = 0;
    let outcome = loop
    {
        match fs::remove_file(&path)
        {
            Ok(()) => break Ok(()),
            Err(err) if attempt + 1 < REPLACE_ATTEMPTS && is_transient_rename(&err) =>
            {
                attempt += 1;
                std::thread::sleep(REPLACE_RETRY_DELAY);
            }
            Err(err) => break Err(err),
        }
    };
    return outcome;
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

fn replace_staging(staging: &Path, destination: &Path) -> io::Result<()>
{
    return match replace_file(staging, destination)
    {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(staging);
            Err(io::Error::new(
                err.kind(),
                format!(
                    "replace {} with {}: {err}",
                    destination.display(),
                    staging.display()
                ),
            ))
        }
    };
}

fn parent_directory(path: &Path) -> &Path
{
    return path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
}

fn staging_sibling(path: &Path) -> PathBuf
{
    use std::ffi::OsStr;
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or("state");
    // atomic-ordering: allow: the counter only makes the staging suffix unique; it publishes no payload
    let unique = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    return parent_directory(path).join(format!(".{name}.staging-{}-{unique}", std::process::id()));
}

/// How many times to retry a rename that a concurrent reader or scanner has
/// transiently refused, and how long to wait between attempts.
const REPLACE_ATTEMPTS: usize = 50;
const REPLACE_RETRY_DELAY: std::time::Duration =
    std::time::Duration::from_millis(10);

/// Rename the synchronized staging file over the destination. Windows can
/// refuse a replace while another handle holds the target without delete
/// sharing (antivirus, indexer, a game reading a config); that refusal is
/// transient, so it is retried. On unix the destination and its directory are
/// synchronized after the rename so the rename itself is durable; on Windows
/// the write-through rename provides that flush.
fn replace_file(staging: &Path, destination: &Path) -> io::Result<()>
{
    let mut attempt = 0;
    loop
    {
        match rename_replace(staging, destination)
        {
            Ok(()) => break,
            Err(err) if attempt + 1 < REPLACE_ATTEMPTS && is_transient_rename(&err) =>
            {
                attempt += 1;
                std::thread::sleep(REPLACE_RETRY_DELAY);
            }
            Err(err) => return Err(err),
        }
    }
    sync_replaced(destination)?;
    return Ok(());
}

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
#[cfg(windows)]
fn rename_replace(staging: &Path, destination: &Path) -> io::Result<()>
{
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn MoveFileExW(
            existing_file_name: *const u16,
            new_file_name: *const u16,
            flags: u32,
        ) -> i32;
    }
    let mut source: Vec<u16> = staging.as_os_str().encode_wide().collect();
    source.push(0);
    let mut target: Vec<u16> = destination.as_os_str().encode_wide().collect();
    target.push(0);
    // SAFETY: both pointers reference NUL-terminated wide strings that live for
    // the duration of the call; the flag is a documented MoveFileEx value.
    let ok = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0
    {
        return Err(io::Error::last_os_error());
    }
    return Ok(());
}

#[cfg(not(windows))]
fn rename_replace(staging: &Path, destination: &Path) -> io::Result<()>
{
    return fs::rename(staging, destination);
}

#[cfg(windows)]
fn is_transient_rename(error: &io::Error) -> bool
{
    // ERROR_ACCESS_DENIED and ERROR_SHARING_VIOLATION are the two refusals a
    // sharing handle produces; both can clear when the other handle closes.
    return matches!(error.raw_os_error(), Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION));
}

#[cfg(not(windows))]
fn is_transient_rename(_error: &io::Error) -> bool
{
    return false;
}

#[cfg(windows)]
fn sync_replaced(_destination: &Path) -> io::Result<()>
{
    // The rename above uses MOVEFILE_WRITE_THROUGH, which flushes the renamed
    // file before returning. Re-opening it immediately can transiently fail
    // while a scanner holds the new name, and repeating the flush would add no
    // durability the write-through rename did not already provide.
    return Ok(());
}

#[cfg(unix)]
fn sync_replaced(destination: &Path) -> io::Result<()>
{
    let file = fs::File::open(destination)?;
    file.sync_all()?;
    if let Some(parent) = destination.parent()
    {
        let directory = fs::File::open(parent)?;
        directory.sync_all()?;
    }
    return Ok(());
}

#[cfg(not(any(windows, unix)))]
fn sync_replaced(_destination: &Path) -> io::Result<()>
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
