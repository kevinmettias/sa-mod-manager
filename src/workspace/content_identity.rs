use crate::prelude::*;
use sha2::{Digest, Sha256};
use std::io::Read;

/// Read files in fixed-size chunks so a multi-gigabyte IMG never lands in memory.
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// One file's stable identity inside a package tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TreeFile
{
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

/// A deterministic manifest of every file under a package source. `tree_sha256`
/// covers the relative path, size and content hash of each file in sorted order,
/// so it changes when a file is added, removed, renamed, resized or edited.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PackageTreeManifest
{
    pub(crate) files: Vec<TreeFile>,
    pub(crate) tree_sha256: String,
    pub(crate) total_bytes: u64,
}

/// SHA-256 of a file, formatted as `sha256:<lowercase hex>`.
pub(crate) fn sha256_file(path: &Path) -> Result<String, AppError>
{
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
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
        hasher.update(&buffer[..read]);
    }
    return Ok(format_hash(hasher.finalize()));
}

/// SHA-256 of an in-memory value, formatted like [`sha256_file`].
pub(crate) fn sha256_bytes(bytes: &[u8]) -> String
{
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    return format_hash(hasher.finalize());
}

/// Hash every file under `root` into a deterministic tree manifest. A file root
/// is treated as a one-file tree so archive-free packages share the same path.
pub(crate) fn hash_tree(root: &Path) -> Result<PackageTreeManifest, AppError>
{
    ensure_no_reparse_points(root)?;
    let files = if root.is_file()
    {
        vec![root.to_path_buf()]
    }
    else
    {
        collect_files_recursive(root)?
    };
    let mut entries = Vec::with_capacity(files.len());
    let mut total_bytes = 0u64;
    for file in files
    {
        let relative = file.strip_prefix(root).unwrap_or(&file);
        let path = relative.to_string_lossy().replace('\\', "/");
        let size = fs::metadata(&file)
            .with_context(|| format!("metadata {}", file.display()))?
            .len();
        total_bytes = total_bytes.saturating_add(size);
        entries.push(TreeFile {
            path,
            size,
            sha256: sha256_file(&file)?,
        });
    }
    let tree_sha256 = tree_digest(&mut entries);
    return Ok(PackageTreeManifest {
        files: entries,
        tree_sha256,
        total_bytes,
    });
}

/// The canonical digest over a set of file entries, sorted by path. Callers
/// that already have per-file hashes (a snapshot store) reuse this instead of
/// re-reading the tree.
pub(crate) fn tree_digest(entries: &mut [TreeFile]) -> String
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
        hasher.update([b'\n']);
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
    fn sha256_matches_the_known_abc_vector()
    {
        assert_eq!(
            sha256_bytes(b"abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hash_tree_is_deterministic_and_detects_edits()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-treehash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("nested"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("z.txt"), "z")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("nested/a.txt"), "a")
            .expect("the test fixture is created before this assertion reads it");

        let first = hash_tree(&root).expect("hash the fixture");
        let second = hash_tree(&root).expect("hash the fixture again");
        assert_eq!(first, second);
        assert_eq!(first.files.len(), 2);
        assert_eq!(first.files[0].path, "nested/a.txt");
        assert_eq!(first.total_bytes, 2);

        fs::write(root.join("nested/a.txt"), "changed")
            .expect("the test fixture is created before this assertion reads it");
        let changed = hash_tree(&root).expect("hash the edited fixture");
        assert_ne!(first.tree_sha256, changed.tree_sha256);

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
}
