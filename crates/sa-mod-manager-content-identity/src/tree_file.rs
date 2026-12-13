//! One file's stable identity inside a package tree.

use serde::{Deserialize, Serialize};

/// One file's stable identity inside a package tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeFile
{
    /// The file's path relative to the package root.
    pub path: String,
    /// The file's size, in bytes.
    pub size: u64,
    /// The file's SHA-256 digest, prefixed with `sha256:`.
    pub sha256: String,
}
