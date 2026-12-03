use crate::prelude::*;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `text` to `path` via a sibling staging file, fsync, then an atomic
/// replace. A crash leaves either the old file or the new one, never a
/// truncated control file (profile, mod config, import manifest).
pub(crate) fn write_text_atomic(path: &Path, text: &str) -> Result<(), AppError>
{
    return write_bytes_atomic(path, text.as_bytes());
}

/// Byte-level form of [`write_text_atomic`] for content that is not UTF-8:
/// legacy Windows code-page configs and presets written back in the encoding
/// they were read in.
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError>
{
    let parent = parent_directory(path);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(path);
    {
        let mut file = fs::File::create(&staging)
            .with_context(|| format!("create staging file {}", staging.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    return replace_staging(&staging, path);
}

/// Copy `source` over `destination` through a sibling staging file, fsync, then
/// an atomic replace. User data (a save, a restored original file) is never
/// left truncated if the process or the machine dies mid-copy.
pub(crate) fn copy_file_atomic(source: &Path, destination: &Path) -> Result<(), AppError>
{
    let parent = parent_directory(destination);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(destination);
    let copied = copy_and_sync(source, &staging);
    if let Err(err) = copied
    {
        let _ = fs::remove_file(&staging);
        return Err(err);
    }
    return replace_staging(&staging, destination);
}

fn copy_and_sync(source: &Path, staging: &Path) -> Result<(), AppError>
{
    let mut input = fs::File::open(source)
        .with_context(|| format!("open copy source {}", source.display()))?;
    let mut output = fs::File::create(staging)
        .with_context(|| format!("create staging copy {}", staging.display()))?;
    io::copy(&mut input, &mut output).with_context(|| {
        format!(
            "copy {} to {}",
            source.display(),
            staging.display()
        )
    })?;
    output.sync_all()?;
    // `fs::copy` carries permission bits; keep them so a read-only source is
    // not silently made writable by staging through create().
    if let Ok(metadata) = fs::metadata(source)
    {
        let _ = fs::set_permissions(staging, metadata.permissions());
    }
    return Ok(());
}

fn replace_staging(staging: &Path, destination: &Path) -> Result<(), AppError>
{
    let replaced = replace_file(staging, destination);
    return match replaced
    {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(staging);
            Err(AppError::from(err).context(format!(
                "replace {} with {}",
                destination.display(),
                staging.display()
            )))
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
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or("state");
    // atomic-ordering: allow: the counter only makes the staging suffix unique; it publishes no payload
    let unique = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    return parent_directory(path).join(format!(
        ".{name}.staging-{}-{unique}",
        std::process::id()
    ));
}

#[cfg(windows)]
fn replace_file(staging: &Path, destination: &Path) -> io::Result<()>
{
    use std::os::windows::ffi::OsStrExt;

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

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
    // the duration of the call; flags are documented MoveFileEx values.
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
fn replace_file(staging: &Path, destination: &Path) -> io::Result<()>
{
    return fs::rename(staging, destination);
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
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("enbseries.ini");
        // 0xE7 is "ç" in Windows-1252 and invalid on its own as UTF-8.
        let bytes = [b'[', b'a', b']', b'\r', b'\n', b'k', b'=', 0xE7_u8];
        write_bytes_atomic(&path, &bytes).expect("write bytes");
        assert_eq!(fs::read(&path).expect("read back"), bytes);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_failed_copy_leaves_the_destination_and_no_staging_file()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-atomic-copy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let destination = root.join("save.sav");
        fs::write(&destination, b"live").expect("write fixture");
        let error = copy_file_atomic(&root.join("missing.sav"), &destination)
            .expect_err("a missing source fails");
        assert!(error.to_string().contains("copy"), "{error}");
        assert_eq!(
            fs::read(&destination).expect("read destination"),
            b"live",
            "the live file is untouched"
        );
        let leftovers: Vec<_> = fs::read_dir(&root)
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".staging-"))
            .collect();
        assert!(leftovers.is_empty(), "no staging file should remain");

        let source = root.join("snapshot.sav");
        fs::write(&source, b"snapshot").expect("write fixture");
        copy_file_atomic(&source, &destination).expect("copy snapshot");
        assert_eq!(fs::read(&destination).expect("read back"), b"snapshot");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn writes_and_replaces_atomically()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-atomic-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("profile.json");
        write_text_atomic(&path, "{\"a\":1}").expect("first write");
        write_text_atomic(&path, "{\"a\":2}").expect("replacement write");
        assert_eq!(fs::read_to_string(&path).expect("read back"), "{\"a\":2}");
        let leftovers: Vec<_> = fs::read_dir(&root)
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().contains(".staging-"))
            .collect();
        assert!(leftovers.is_empty(), "no staging file should remain");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
