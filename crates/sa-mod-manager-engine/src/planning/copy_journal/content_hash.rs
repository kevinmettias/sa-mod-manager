//! Streaming FNV and SHA-256 file hashes and the identical-destination check.

use std::io::Read;
use sha2::{Digest, Sha256};
use super::{Path, AppError, ErrorContext, fs};

/// Reused per-file read buffer size for streaming copy/hash. Bounds memory to
/// this regardless of file size (game `.img` archives are multi-GB).
pub(super) const HASH_BUFFER_BYTES: usize = 64 * 1024;

pub(super) const FNV_OFFSET: u64 = 0xcbf29ce484222325;

pub(super) const FNV_PRIME: u64 = 0x100000001b3;

/// Whether the destination already holds exactly the source bytes. Size is
/// checked first so a different-sized file never pays for two hashes. Hashes
/// come from the size+mtime cache, so an unchanged profile re-stats files
/// instead of re-reading them.
pub(crate) fn destination_is_identical(
    source: &Path,
    dest: &Path,
    game_root: &Path,
) -> Result<bool, AppError>
{
    if !dest.exists()
    {
        return Ok(false);
    }
    let source_size = fs::metadata(source)
        .with_context(|| format!("metadata {}", source.display()))?
        .len();
    let dest_size = fs::metadata(dest)
        .with_context(|| format!("metadata {}", dest.display()))?
        .len();
    if source_size != dest_size
    {
        return Ok(false);
    }
    return Ok(
        super::super::hash_cache::cached_content_hash(game_root, source)?
            == super::super::hash_cache::cached_content_hash(game_root, dest)?,
    );
}

/// A SHA-256 digest is 64 hex characters.
pub(super) const SHA256_HEX_BYTES: usize = 64;

pub(in crate::planning) fn file_hash(path: &Path) -> Result<String, AppError>
{
    return Ok(file_hashes(path)?.0);
}

/// One streaming pass yielding the journal's FNV hash and a content-addressing
/// SHA-256. The store key uses SHA-256 so a non-cryptographic FNV collision can
/// never deduplicate two different originals into one backup.
pub(in crate::planning) fn file_hashes(path: &Path) -> Result<(String, String), AppError>
{
    // Stream the file through one reused fixed buffer instead of reading it all
    // into a Vec. Folding FNV chunk-by-chunk yields the same hash as folding the
    // whole file, so existing journal hashes still verify.
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    let mut sha = Sha256::new();
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("read {}", path.display()))?;
        if read == 0
        {
            break;
        }
        let chunk = buffer
            .get(..read)
            .ok_or_else(|| std::io::Error::other("a read reported more bytes than its buffer holds"))
            .with_context(|| format!("read {}", path.display()))?;
        sha.update(chunk);
        for &byte in chunk
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    let mut hex = String::with_capacity(SHA256_HEX_BYTES);
    for byte in sha.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return Ok((format!("fnv64:{hash:016x}"), format!("sha256:{hex}")));
}
