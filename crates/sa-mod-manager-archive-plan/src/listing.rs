//! The entries an archive holds and what is wrong with it.

use std::collections::BTreeMap;

/// One stored file: its name, and the bytes the archive keeps for it exactly
/// as stored (a compressed entry is listed compressed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveEntry
{
    pub name: String,
    pub offset: u64,
    pub length: u64,
    /// Whether the stored bytes are compressed or encrypted, and not the file
    /// itself.
    pub packed: bool,
}

/// Everything an archive holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArchiveListing
{
    pub entries: Vec<ArchiveEntry>,
    /// Structural faults: a listing with any is not a valid archive.
    pub problems: Vec<String>,
}

impl ArchiveListing
{
    /// The entry with this name, compared as the games do: without case.
    pub fn find(&self, name: &str) -> Option<&ArchiveEntry>
    {
        return self
            .entries
            .iter()
            .find(|entry| return entry.name.eq_ignore_ascii_case(name));
    }

    /// Add the faults every format shares: two entries under one name, and two
    /// entries that share stored bytes.
    #[must_use]
    pub fn with_shared_checks(mut self) -> Self
    {
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        for entry in &self.entries
        {
            let seen = names.entry(entry.name.to_ascii_lowercase()).or_default();
            *seen = seen.saturating_add(1);
        }
        for (name, count) in names.into_iter().filter(|(_, count)| return *count > 1)
        {
            self.problems.push(format!("{count} entries are named `{name}`"));
        }
        let mut ranges: Vec<&ArchiveEntry> =
            self.entries.iter().filter(|entry| return entry.length > 0).collect();
        ranges.sort_by_key(|entry| return (entry.offset, entry.length));
        let mut overlaps = Vec::new();
        for (before, after) in ranges.iter().zip(ranges.iter().skip(1))
        {
            if before.offset.saturating_add(before.length) > after.offset
            {
                overlaps.push(format!("`{}` and `{}` share stored bytes", before.name, after.name));
            }
        }
        self.problems.extend(overlaps);
        return self;
    }

    /// The first fault, for a caller that must refuse a damaged archive.
    pub fn first_problem(&self) -> Option<&str>
    {
        return self.problems.first().map(String::as_str);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn entry(name: &str, offset: u64, length: u64) -> ArchiveEntry
    {
        return ArchiveEntry { name: name.to_string(), offset, length, packed: false };
    }

    #[test]
    fn shared_checks_report_duplicate_names_and_overlapping_ranges()
    {
        let sound = ArchiveListing {
            entries: vec![entry("b", 16, 8), entry("a", 0, 16), entry("empty", 4, 0)],
            problems: Vec::new(),
        }
        .with_shared_checks();
        assert_eq!(sound.first_problem(), None, "{:?}", sound.problems);

        let damaged = ArchiveListing {
            entries: vec![entry("a", 0, 17), entry("A", 16, 8)],
            problems: Vec::new(),
        }
        .with_shared_checks();
        let text = damaged.problems.join("; ");
        assert_eq!(damaged.problems.len(), 2, "{text}");
        assert!(text.contains("named `a`"), "{text}");
        assert!(text.contains("share stored bytes"), "{text}");
    }
}
