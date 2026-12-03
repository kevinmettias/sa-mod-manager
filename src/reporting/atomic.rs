use crate::prelude::*;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `text` to `path` via a sibling temp file, fsync, then an atomic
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
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or("state");
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{name}.tmp-{}-{unique}",
        std::process::id()
    ));
    {
        let mut file = fs::File::create(&temp)
            .with_context(|| format!("create temp file {}", temp.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    return match replace_file(&temp, path)
    {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(AppError::from(err).context(format!(
                "replace {} with {}",
                path.display(),
                temp.display()
            )))
        }
    };
}

#[cfg(windows)]
fn replace_file(temp: &Path, destination: &Path) -> io::Result<()>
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

    let mut source: Vec<u16> = temp.as_os_str().encode_wide().collect();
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
fn replace_file(temp: &Path, destination: &Path) -> io::Result<()>
{
    return fs::rename(temp, destination);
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
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "no temp file should remain");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
