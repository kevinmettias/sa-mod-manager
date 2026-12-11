use crate::prelude::*;

#[derive(Default)]
pub(crate) struct ArchiveEntryFields
{
    pub(crate) path: Option<String>,
    pub(crate) size: u64,
    pub(crate) is_dir: bool,
    /// Whether the `----------` line that ends 7-Zip's description of the
    /// archive itself has been read; only lines after it describe entries.
    pub(crate) past_header: bool,
}

impl ArchiveEntryFields
{
    pub(crate) fn flush_into(&mut self, entries: &mut Vec<PackageEntry>)
    {
        let Some(path) = self.path.take() else {
            return;
        };
        // Absolute entries are not package content (7-Zip's `-slt` header names
        // the archive itself this way), and an entry that tries to escape is
        // refused at extraction; never surface either as an entry.
        let drive_qualified = path.as_bytes().get(1) == Some(&b':');
        if path.is_empty() || drive_qualified || path.starts_with('/')
        {
            return;
        }
        entries.push(PackageEntry {
            path,
            size: self.size,
            is_dir: self.is_dir,
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn absolute_archive_paths_are_not_entries()
    {
        let mut entries = Vec::new();
        let mut fields = ArchiveEntryFields {
            path: Some("E:/Mods/archive.7z".to_string()),
            ..Default::default()
        };
        fields.flush_into(&mut entries);
        fields.path = Some("SR3/Readme.txt".to_string());
        fields.flush_into(&mut entries);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "SR3/Readme.txt");
    }
}
