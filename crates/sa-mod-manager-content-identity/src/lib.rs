//! Content identity primitives extracted for reuse by XVPE.
#![doc = include_str!("../docs/api/lib.md")]


// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use sha2::{Digest, Sha256};

/// One byte becomes two hex characters.
const HEX_CHARS_PER_BYTE: usize = 2;
#[cfg(test)]
const SAMPLE_SIZE: u64 = 4;
use std::io::Read;
use std::path::Path;

mod package_tree_manifest;
mod safe_name;
mod tree_file;

pub use package_tree_manifest::PackageTreeManifest;
pub use safe_name::{ascii_only_safe_name, safe_name};
pub use tree_file::TreeFile;

/// Read files in fixed-size chunks so a multi-gigabyte archive never lands in
/// memory.
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// SHA-256 of a file, formatted as `sha256:<lowercase hex>`.
#[doc = include_str!("../docs/api/sha256_file.md")]
pub fn sha256_file(path: &Path) -> std::io::Result<String>
{
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = file.read(&mut buffer)?;
        if read == 0
        {
            break;
        }
        let filled = buffer.get(..read).ok_or_else(|| {
            std::io::Error::other("File::read returned more bytes than the buffer holds")
        })?;
        hasher.update(filled);
    }
    return Ok(format_hash(hasher.finalize()));
}

/// SHA-256 of an in-memory value, formatted like [`sha256_file`].
pub fn sha256_bytes(bytes: &[u8]) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    return format_hash(hasher.finalize());
}

/// The canonical digest over a set of file entries, sorted by path.
#[doc = include_str!("../docs/api/tree_digest.md")]
pub fn tree_digest(entries: &mut [TreeFile]) -> String
{
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let mut hasher = Sha256::new();
    for entry in entries
    {
        hasher.update(entry.path.as_bytes());
        hasher.update([0]);
        hasher.update(entry.size.to_le_bytes());
        hasher.update([0]);
        hasher.update(entry.sha256.as_bytes());
        hasher.update(*b"\n");
    }
    return format_hash(hasher.finalize());
}

fn format_hash(digest: impl AsRef<[u8]>) -> String
{
    let bytes = digest.as_ref();
    let mut out = String::with_capacity(
        "sha256:".len().saturating_add(bytes.len().saturating_mul(HEX_CHARS_PER_BYTE)),
    );
    out.push_str("sha256:");
    for byte in bytes
    {
        out.push_str(&format!("{byte:02x}"));
    }
    return out;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn tree_digest_is_order_independent_and_content_sensitive()
    {
        let entry = |path: &str, sha: &str| TreeFile {
            path: path.to_string(),
            size: SAMPLE_SIZE,
            sha256: sha.to_string(),
        };
        let mut first = vec![entry("b.dat", "sha256:bb"), entry("a.dat", "sha256:aa")];
        let mut reordered = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:bb")];
        assert_eq!(tree_digest(&mut first), tree_digest(&mut reordered));
        let mut changed = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:cc")];
        assert_ne!(tree_digest(&mut first), tree_digest(&mut changed));
    }
}
