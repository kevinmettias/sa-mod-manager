//! Per-source file counts and byte totals over a package's files, indexed once per plan.

use super::{BTreeSet, normalize_path, is_documentation_file_name, PackageReport};

/// Per-source (file count, total bytes) over a package's file entries,
/// precomputed once and queried by prefix in O(log n + matches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SourceStats
{
    pub(super) file_count: usize,
    pub(super) total_bytes: u64,
}

pub(super) struct SourceStatsIndex
{
    /// Normalized file paths with sizes, sorted by path.
    pub(super) entries: Vec<(String, u64)>,
    pub(super) total: SourceStats,
}

impl SourceStatsIndex
{
        /// Every file under `source`, relative to it, for overlay detection.
    pub(super) fn relative_paths(&self, source: &str) -> BTreeSet<String>
    {
        let source = normalize_path(source);
        let prefix = if source == "."
        {
            String::new()
        }
        else
        {
            format!("{source}/")
        };
        return self
            .entries
            .iter()
            .filter_map(|(path, _)| path.strip_prefix(&prefix))
            .filter(|relative| !relative.is_empty() && !is_documentation_file_name(relative))
            .map(str::to_string)
            .collect();
    }

    pub(super) fn new(report: &PackageReport) -> Self
    {
        let mut entries: Vec<(String, u64)> = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| (normalize_path(&entry.path), entry.size))
            .collect();
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let total = SourceStats {
            file_count: entries.len(),
            total_bytes: entries.iter().map(|(_, size)| size).sum(),
        };
        return Self { entries, total };
    }

    pub(super) fn stats(&self, source: &str) -> SourceStats
    {
        let source = normalize_path(source);
        if source == "."
        {
            return self.total;
        }
        let mut file_count = 0;
        let mut total_bytes = 0;
        // Exact match (a single file whose path equals the source).
        if let Ok(idx) = self
            .entries
            .binary_search_by(|(path, _)| path.as_str().cmp(&source))
        {
            file_count += 1;
            total_bytes += self.entries[idx].1;
        }
        // Files under `source/` form a contiguous sorted range.
        let prefix = format!("{source}/");
        let start = self
            .entries
            .partition_point(|(path, _)| path.as_str() < prefix.as_str());
        for (path, size) in &self.entries[start..]
        {
            if path.starts_with(&prefix)
            {
                file_count += 1;
                total_bytes += size;
            }
            else
            {
                break;
            }
        }
        return SourceStats {
            file_count,
            total_bytes,
        };
    }
}
