// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A nested archive discovered while deeply inspecting a package. Deep
/// inspection only lists these (plus one bounded extraction pass) so the user
/// can see what an outer archive actually contains before importing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NestedArchiveInfo
{
    pub(crate) path: String,
    pub(crate) depth: usize,
    pub(crate) shape: PackageShape,
    pub(crate) entry_count: usize,
    pub(crate) bytes: u64,
}

impl NestedArchiveInfo
{
    pub(crate) fn describe(&self) -> String
    {
        return format!(
            "{} (depth {}, shape {}, {} entries, {} bytes)",
            self.path,
            self.depth,
            self.shape.as_str(),
            self.entry_count,
            self.bytes
        );
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the nested package under judgment is what these name.
    const SAMPLE_DEPTH: usize = 2;
    const SAMPLE_ENTRY_COUNT: usize = 3;
    const SAMPLE_BYTES: u64 = 42;

    #[test]
    fn describes_nested_archive()
    {
        let info = NestedArchiveInfo {
            path: "inner/mod.zip".to_string(),
            depth: SAMPLE_DEPTH,
            shape: PackageShape::CleoPackage,
            entry_count: SAMPLE_ENTRY_COUNT,
            bytes: SAMPLE_BYTES,
        };
        assert!(info.describe().contains("inner/mod.zip"));
        assert!(info.describe().contains("cleo-package"));
    }
}
