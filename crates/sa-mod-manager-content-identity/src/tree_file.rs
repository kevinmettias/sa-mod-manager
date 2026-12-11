//! One file's stable identity inside a package tree.

use serde::{Deserialize, Serialize};

/// One file's stable identity inside a package tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeFile
{
    pub path: String,
    pub size: u64,
    pub sha256: String,
}
