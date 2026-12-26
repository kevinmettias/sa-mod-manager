//! The file access the codecs need, and its host file-system implementation.

use std::fs;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::Path;

use sha2::{Digest, Sha256};

/// Read-only access to install files by path relative to the install root, with
/// `/` between folders. Implemented by the host file system here and by the
/// sandboxed guest through its contained host imports.
pub trait FileSource
{
    /// The length of a file, or `None` when it does not exist.
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>;

    /// Exactly `length` bytes from `offset`.
    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>;

    /// The absolute offset of the first 32-byte window inside `range` whose
    /// SHA-256 is `fingerprint`, testing every `step` bytes.
    fn find_sha256_window(
        &self,
        path: &str,
        range: Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>;
}

/// Install files on the host file system.
pub struct HostFileSource<'a>
{
    install_root: &'a Path,
}

impl<'a> HostFileSource<'a>
{
    #[must_use]
    pub fn new(install_root: &'a Path) -> Self
    {
        return Self { install_root };
    }
}

impl FileSource for HostFileSource<'_>
{
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>
    {
        return match fs::metadata(self.install_root.join(path))
        {
            Ok(metadata) if metadata.is_file() => Ok(Some(metadata.len())),
            Ok(_) => Ok(None),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(err) => Err(format!("read `{path}`: {err}")),
        };
    }

    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>
    {
        let mut file = fs::File::open(self.install_root.join(path))
            .map_err(|err| format!("open `{path}`: {err}"))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|err| format!("seek in `{path}`: {err}"))?;
        let mut bytes = vec![0u8; length];
        file.read_exact(&mut bytes)
            .map_err(|err| format!("read {length} bytes at {offset} of `{path}`: {err}"))?;
        return Ok(bytes);
    }

    fn find_sha256_window(
        &self,
        path: &str,
        range: Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>
    {
        let length = range
            .end
            .checked_sub(range.start)
            .and_then(|length| usize::try_from(length).ok())
            .ok_or_else(|| format!("invalid search range in `{path}`"))?;
        let bytes = self.read_range(path, range.start, length)?;
        let step = usize::try_from(step).unwrap_or(1).max(1);
        for (index, window) in bytes.windows(fingerprint.len()).step_by(step).enumerate()
        {
            if Sha256::digest(window).as_slice() == fingerprint.as_slice()
            {
                let relative = index.saturating_mul(step);
                return Ok(u64::try_from(relative)
                    .ok()
                    .and_then(|relative| range.start.checked_add(relative)));
            }
        }
        return Ok(None);
    }
}
