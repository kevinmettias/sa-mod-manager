//! Collects the links in a mod's readme-like files and rejects lines that credit a dependency.

use crate::planning::external_download_url;
use super::{Path, BTreeSet};

/// How much of a matching line an explanation quotes.
pub(super) const MAX_SNIPPET_CHARS: usize = 160;

/// Every URL in a mod's readme-like files, with the file name and the line as
/// evidence. Bounded so a package with hundreds of documentation files stays
/// cheap.
pub(super) fn readme_urls(source_root: &Path) -> Vec<(String, String, String)>
{
    let mut urls = Vec::new();
    let mut seen = BTreeSet::new();
    for (evidence, text) in super::super::readme_scan::readme_documents(source_root)
    {
        for line in text.lines()
        {
            let Some(url) = external_download_url(line, None) else {
                continue;
            };
            if seen.insert(url.clone())
            {
                let line = line.trim().chars().take(MAX_SNIPPET_CHARS).collect::<String>();
                urls.push((url, evidence.clone(), line));
            }
        }
    }
    return urls;
}

pub(super) const MARKERS: [&str; 18] = [
    "credit", "thanks", "thank ", "based on", "powered by", "uses ", "using ",
    "library", "libraries", "dependency", "dependencies", "requires", "required",
    "require ", "made with", "built with", "tools used", "template",
];

/// A line that credits or declares a bundled/library dependency rather than
/// pointing at the mod's own downloads.
pub(super) fn is_credit_or_dependency_line(line: &str) -> bool
{
    let lower = line.to_ascii_lowercase();
    return MARKERS.iter().any(|marker| lower.contains(marker));
}
