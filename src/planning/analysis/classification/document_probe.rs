//! Which unnamed documents are read to see whether they declare install instructions.

use super::{PackageEntry, file_name, is_readme_name, is_text_document_name, is_legal_document_name, Path, read_package_text_file};

/// A document whose opening lines declare installation instructions is a
/// readme even when its name does not say so (`informations.txt`, mangled or
/// non-Latin names). The probe reads at most this much of a document.
pub(in crate::planning::analysis) const README_PROBE_MAX_BYTES: usize = 64 * 1024;

/// How many unnamed documents may be probed when reads are in-process zip
/// reads, and when each read costs an external 7-Zip extraction.
pub(in crate::planning::analysis) const README_PROBE_LIMIT: usize = 512;

pub(in crate::planning::analysis) const README_PROBE_LIMIT_ARCHIVE: usize = 12;

pub(in crate::planning::analysis) fn should_probe_document(entry: &PackageEntry, probes_left: &mut usize) -> bool
{
    let probe_budget_available = !entry.is_dir
        && *probes_left > 0
        && entry.size <= README_PROBE_MAX_BYTES as u64;
    if !probe_budget_available
    {
        return false;
    }
    let name = file_name(&entry.path.to_ascii_lowercase()).to_string();
    // Probe only text documents that carry no readme keyword: a readme is
    // already collected, and license prose is never installation guidance.
    let probeable_document = !is_readme_name(&name)
        && is_text_document_name(&name)
        && !is_legal_document_name(&name);
    if !probeable_document
    {
        return false;
    }
    *probes_left = probes_left.saturating_sub(1);
    return true;
}

pub(in crate::planning::analysis) fn is_document_declaring_installation(package: &Path, path: &str) -> bool
{
    let Ok(Some(head)) = read_package_text_file(package, path, README_PROBE_MAX_BYTES) else {
        return false;
    };
    let lower = head.to_ascii_lowercase();
    return lower.contains("installation")
        || lower.contains("how to install")
        || lower.contains("instructions");
}
