//! The optional SHA-256 pin a provider file must match before it is loaded.

/// Enforce an optional pinned hash. No expected hash means the user has not
/// pinned one; a set hash must match before LoadLibraryW runs.
pub(super) fn hash_gate(expected: Option<&str>, actual: Option<&str>) -> Result<(), String>
{
    let Some(expected) = expected else {
        return Ok(());
    };
    return match actual
    {
        Some(actual) if actual == expected => Ok(()),
        Some(actual) => Err(format!(
            "provider hash {actual} does not match the configured vfs_provider_sha256 {expected}; refusing to load"
        )),
        None => Err(
            "the provider could not be hashed; refusing to load because vfs_provider_sha256 is set"
                .to_string(),
        ),
    };
}
