//! Streaming a file into a staged sibling while hashing it, then renaming it over the destination.

use std::io::Read;
use super::{log_warn, Path, AppError, fs, ErrorContext, HASH_BUFFER_BYTES, FNV_OFFSET, Write, FNV_PRIME, PathBuf};

/// Stream `source` to `dest` through one reused buffer, returning the FNV hash
/// of the bytes written. A single read of `source` replaces the previous
/// copy-then-reread-to-hash, roughly halving disk reads per file.
///
/// The bytes are staged into a sibling temp file and then atomically renamed
/// over `dest`, so an observer (or a crash) never sees a half-written mix: the
/// visible destination is only ever the complete previous file or the complete
/// new one. Destinations within a copy tree are distinct, so the temp name
/// derived from `dest` cannot collide across concurrent workers.
pub(super) fn copy_and_hash(source: &Path, dest: &Path) -> Result<String, AppError>
{
    let temp = temporary_sibling(dest);
    let hash = match stream_copy_to_temporary_file(source, &temp) {
        Ok(hash) => hash,
        Err(err) => {
            if let Err(cleanup_err) = fs::remove_file(&temp)
            {
                log_warn!("could not remove failed temp file {}: {cleanup_err}", temp.display());
            }
            return Err(err);
        }
    };
    // The rename replaces an existing destination on both Windows and Unix,
    // making the swap atomic. The staged bytes were fsynced before this point,
    // so the rename can never expose a renamed-but-empty destination.
    if let Err(err) = replace_destination(&temp, dest)
    {
        if let Err(cleanup_err) = fs::remove_file(&temp)
        {
            log_warn!("could not remove unrenamed temp file {}: {cleanup_err}", temp.display());
        }
        return Err(
            AppError::from(err).context(format!("replace {} with staged copy", dest.display()))
        );
    }
    return Ok(format!("fnv64:{hash:016x}"));
}

pub(super) fn stream_copy_to_temporary_file(source: &Path, temp: &Path) -> Result<u64, AppError>
{
    let mut input = fs::File::open(source).with_context(|| format!("open {}", source.display()))?;
    let mut output =
        fs::File::create(temp).with_context(|| format!("create {}", temp.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = input
            .read(&mut buffer)
            .with_context(|| format!("read {}", source.display()))?;
        if read == 0
        {
            break;
        }
        let chunk = buffer
            .get(..read)
            .ok_or_else(|| std::io::Error::other("a read reported more bytes than its buffer holds"))
            .with_context(|| format!("read {}", source.display()))?;
        output
            .write_all(chunk)
            .with_context(|| format!("write {}", temp.display()))?;
        for &byte in chunk
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    // Force the staged bytes durable before the caller renames them into place.
    output
        .sync_all()
        .with_context(|| format!("sync {}", temp.display()))?;
    return Ok(hash);
}

/// Move a staged file over `dest`. Windows refuses to rename over a read-only
/// file, and files copied from a game disc keep that attribute: every run or
/// install that deployed over one failed with "Access is denied". The
/// destination's bytes are already backed up by then, so its attribute is
/// cleared before the rename. A scanner or indexer briefly holding the
/// destination refuses the rename too; that refusal clears, so the replace is
/// retried as every state write's is, instead of failing the whole run.
pub(super) fn replace_destination(staged: &Path, dest: &Path) -> std::io::Result<()>
{
    sa_mod_manager_file_system::clear_read_only(dest)?;
    return sa_mod_manager_file_system::replace_with_staged(staged, dest);
}

/// A staging path alongside `dest` (same directory, hence same filesystem, so
/// the follow-up rename stays atomic). Rollback removes one a transaction
/// killed mid-copy left behind.
pub(crate) fn temporary_sibling(dest: &Path) -> PathBuf
{
    let mut name = dest.as_os_str().to_os_string();
    name.push(".sa-tmp");
    return PathBuf::from(name);
}
