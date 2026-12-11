//! The deterministic manifest of every file under a package source.

use serde::{Deserialize, Serialize};

use crate::TreeFile;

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
