//! Shared content-addressed object storage.
//!
//! One file per SHA-256, verified after the copy so a changing source cannot
//! poison the store. Save sets, the deployment backup store and update version
//! history are consumers; future provenance/experiment stores can use the same
//! primitive instead of re-implementing hashing and atomic copies.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

pub(crate) struct ContentStore
{
    root: PathBuf,
    /// The backup store predates `ContentStore` and names objects by the bare
    /// hex digest; save sets keep the manifest spelling (`sha256:<hex>`). Both
    /// spellings are stable on disk, so the caller picks one rather than the
    /// store renaming existing objects.
    hex_names: bool,
}

impl ContentStore
{
    pub(crate) fn new(root: PathBuf) -> Self
    {
        return Self {
            root,
            hex_names: false,
        };
    }

    /// A store whose object files are named by the bare lowercase digest.
    pub(crate) fn with_hex_names(root: PathBuf) -> Self
    {
        return Self {
            root,
            hex_names: true,
        };
    }

    /// The object file for a SHA-256. Save sets use `safe_name` of the manifest
    /// hash (usually `sha256:<hex>`); the backup store uses the bare digest.
    pub(crate) fn object_path(&self, sha256: &str) -> PathBuf
    {
        if self.hex_names
        {
            return self.root.join(normalized_hash(sha256));
        }
        return self.root.join(safe_name(sha256));
    }

    pub(crate) fn has_object(&self, sha256: &str) -> bool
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
            // A store object can be damaged after it was written (disk error,
            // partial external copy). Reusing it would silently turn a backup
            // into a corrupt restore, so verify and repair from the source.
            if let Ok(actual) = sha256_file(&object)
                && normalized_hash(&actual) == normalized_hash(sha256)
            {
                return Ok(object);
            }
            log_warn!(
                "repairing corrupt content-store object {}",
                object.display()
            );
            fs::remove_file(&object)?;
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

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    #[test]
    fn stores_verifies_and_deduplicates()
    {
        let root = fixture();
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("source.bin");
        fs::write(&source, b"payload").fixture("source");
        let expected = sha256_file(&source).fixture("hash");
        let store = ContentStore::new(root.join("objects"));
        let first = store.ensure(&source, &expected).fixture("store");
        assert!(first.is_file());
        assert!(store.has_object(&expected));
        // The same object is reused, and a bare hex hash matches the prefixed
        // manifest spelling for verification purposes.
        let bare = expected.strip_prefix("sha256:").fixture("prefix");
        let again = store.ensure(&source, bare).fixture("reuse");
        assert_eq!(again, store.object_path(bare));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn repairs_an_object_damaged_after_it_was_stored()
    {
        let root = fixture();
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("source.bin");
        fs::write(&source, b"payload").fixture("source");
        let expected = sha256_file(&source).fixture("hash");
        let store = ContentStore::with_hex_names(root.join("objects"));
        let object = store.ensure(&source, &expected).fixture("store");
        fs::write(&object, b"damaged").fixture("damage object");
        let repaired = store.ensure(&source, &expected).fixture("repair");
        assert_eq!(sha256_file(&repaired).fixture("hash repaired"), expected);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn refuses_a_hash_mismatch_and_leaves_no_object()
    {
        let root = fixture();
        fs::create_dir_all(&root).fixture("fixture");
        let source = root.join("source.bin");
        fs::write(&source, b"payload").fixture("source");
        let store = ContentStore::new(root.join("objects"));
        let error = store
            .ensure(&source, "sha256:0000")
            .expect_err("mismatch");
        assert!(format!("{error}").contains("hash mismatch"));
        assert!(!store.has_object("sha256:0000"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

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

}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
