//! Shared content-addressed object storage.
//!
//! One file per SHA-256, verified after the copy so a changing source cannot
//! poison the store. Save sets are the first consumer; the backup store,
//! version history and future provenance/experiment stores can adopt the same
//! primitive instead of re-implementing hashing and atomic copies.

use crate::prelude::*;

pub(crate) struct ContentStore
{
    root: PathBuf,
}

impl ContentStore
{
    pub(crate) fn new(root: PathBuf) -> Self
    {
        return Self { root };
    }

    /// The object file for a SHA-256. The spelling matches the existing stores
    /// (`safe_name` of the manifest hash, usually `sha256:<hex>`).
    pub(crate) fn object_path(&self, sha256: &str) -> PathBuf
    {
        return self.root.join(safe_name(sha256));
    }

    pub(crate) fn contains(&self, sha256: &str) -> bool
    {
        return self.object_path(sha256).is_file();
    }

    /// Add `source` under its expected hash (idempotent), verifying the copy.
    pub(crate) fn ensure(
        &self,
        source: &Path,
        sha256: &str,
    ) -> Result<PathBuf, AppError>
    {
        let object = self.object_path(sha256);
        if object.is_file()
        {
            return Ok(object);
        }
        if !source.is_file()
        {
            return Err(AppError::Usage(format!(
                "content source is missing: {}",
                source.display()
            )));
        }
        fs::create_dir_all(&self.root)?;
        copy_file_atomic(source, &object)?;
        let actual = sha256_file(&object)?;
        if normalized_hash(&actual) != normalized_hash(sha256)
        {
            let _ = fs::remove_file(&object);
            return Err(AppError::Tool(format!(
                "content hash mismatch for {} (expected {sha256}, found {actual})",
                source.display()
            )));
        }
        return Ok(object);
    }

}

fn normalized_hash(value: &str) -> String
{
    return value
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(value)
        .to_ascii_lowercase();
}

#[cfg(test)]
mod tests
{
    use super::*;

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return std::env::temp_dir().join(format!(
            "sa-mod-manager-content-store-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
    }

    #[test]
    fn stores_verifies_and_deduplicates()
    {
        let root = fixture();
        fs::create_dir_all(&root).expect("fixture");
        let source = root.join("source.bin");
        fs::write(&source, b"payload").expect("source");
        let expected = sha256_file(&source).expect("hash");
        let store = ContentStore::new(root.join("objects"));
        let first = store.ensure(&source, &expected).expect("store");
        assert!(first.is_file());
        assert!(store.contains(&expected));
        // The same object is reused, and a bare hex hash matches the prefixed
        // manifest spelling for verification purposes.
        let bare = expected.strip_prefix("sha256:").expect("prefix");
        let again = store.ensure(&source, bare).expect("reuse");
        assert_eq!(again, store.object_path(bare));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn refuses_a_hash_mismatch_and_leaves_no_object()
    {
        let root = fixture();
        fs::create_dir_all(&root).expect("fixture");
        let source = root.join("source.bin");
        fs::write(&source, b"payload").expect("source");
        let store = ContentStore::new(root.join("objects"));
        let error = store
            .ensure(&source, "sha256:0000")
            .expect_err("mismatch");
        assert!(format!("{error}").contains("hash mismatch"));
        assert!(!store.contains("sha256:0000"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

}
