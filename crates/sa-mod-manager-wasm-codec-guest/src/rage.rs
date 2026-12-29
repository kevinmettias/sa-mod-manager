//! The game folder as the RAGE format readers see it.

use crate::GameFolder;
use crate::host_files::{contained_file_size, contained_find_sha256_window, read_range_exact, read_unpacked};

use sa_mod_manager_rage_codecs::image_archive::EntryRange;

impl sa_mod_manager_rage_codecs::FileSource for GameFolder
{
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>
    {
        return Ok(contained_file_size(path));
    }

    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>
    {
        return read_range_exact(path, offset, length)
            .ok_or_else(|| format!("read {length} bytes at {offset} of `{path}` failed"));
    }

    fn read_unpacked(&self, path: &str, range: EntryRange, unpacked: usize) -> Result<Vec<u8>, String>
    {
        return read_unpacked(path, range.offset, range.length, unpacked)
            .ok_or_else(|| format!("unpack {} bytes at {} of `{path}` failed", range.length, range.offset));
    }

    fn find_sha256_window(
        &self,
        path: &str,
        range: std::ops::Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>
    {
        let step = i32::try_from(step).map_err(|_| format!("search step {step} is too large"))?;
        return Ok(contained_find_sha256_window(path, range.start, range.end, fingerprint, step));
    }
}
