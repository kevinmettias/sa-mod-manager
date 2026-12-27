// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the content identity under judgment is what these name.
#[cfg(test)]
const SAMPLE_FILE_COUNT: usize = 2;
#[cfg(test)]
const SAMPLE_TOTAL_BYTES: u64 = 2;
pub use sa_mod_manager_content_identity::{TreeFile, tree_digest};
pub(crate) use sa_mod_manager_content_identity::PackageTreeManifest;

/// SHA-256 of a file, formatted as `sha256:<lowercase hex>`. The hashing
/// primitive lives in the `sa-mod-manager-content-identity` crate; this
/// wrapper supplies the manager's error context and security checks.
pub fn sha256_file(path: &Path) -> Result<String, AppError>
{
    return sa_mod_manager_content_identity::sha256_file(path)
        .with_context(|| format!("hash {}", path.display()));
}

/// SHA-256 of an in-memory value, formatted like [`sha256_file`].
pub fn sha256_bytes(bytes: &[u8]) -> String
{
    return sa_mod_manager_content_identity::sha256_bytes(bytes);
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
        assert_eq!(first.files.len(), SAMPLE_FILE_COUNT);
        assert_eq!(first.files.first().expect("the fixture's first file").path, "nested/a.txt");
        assert_eq!(first.total_bytes, SAMPLE_TOTAL_BYTES);

        fs::write(root.join("nested/a.txt"), "changed")
            .expect("the test fixture is created before this assertion reads it");
        let changed = hash_tree(&root).expect("hash the edited fixture");
        assert_ne!(first.tree_sha256, changed.tree_sha256);

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
}
