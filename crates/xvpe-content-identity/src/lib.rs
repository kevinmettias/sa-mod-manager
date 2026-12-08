//! Content identity primitives extracted for reuse by XVPE.
//!
//! These functions only depend on `sha2`, serde and `std`: they hash files and
//! in-memory values and produce a deterministic tree digest. The application's
//! security checks (reparse-point rejection, which files count) stay in the
//! caller, so the same identity rules can be used against any tree.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// Read files in fixed-size chunks so a multi-gigabyte archive never lands in
/// memory.
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// One file's stable identity inside a package tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeFile
{
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// A deterministic manifest of every file under a package source. `tree_sha256`
/// covers the relative path, size and content hash of each file in sorted order,
/// so it changes when a file is added, removed, renamed, resized or edited.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageTreeManifest
{
    pub files: Vec<TreeFile>,
    pub tree_sha256: String,
    pub total_bytes: u64,
}

/// SHA-256 of a file, formatted as `sha256:<lowercase hex>`.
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
        hasher.update(&buffer[..read]);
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

/// The canonical digest over a set of file entries, sorted by path. Callers
/// that already have per-file hashes reuse this instead of re-reading a tree.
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
    let mut out = String::with_capacity("sha256:".len() + bytes.len() * 2);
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
            size: 4,
            sha256: sha.to_string(),
        };
        let mut first = vec![entry("b.dat", "sha256:bb"), entry("a.dat", "sha256:aa")];
        let mut reordered = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:bb")];
        assert_eq!(tree_digest(&mut first), tree_digest(&mut reordered));
        let mut changed = vec![entry("a.dat", "sha256:aa"), entry("b.dat", "sha256:cc")];
        assert_ne!(tree_digest(&mut first), tree_digest(&mut changed));
    }
}
