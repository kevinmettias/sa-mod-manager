//! Caps a gate item's evidence list and says how many lines it left out.

/// The first `limit` evidence lines, plus a line saying how many were left out.
/// The item's detail already counts them; a list that quietly stops at five
/// reads as if it were the whole set.
pub(super) fn capped_evidence(mut entries: Vec<String>, limit: usize, more_suffix: &str) -> Vec<String>
{
    let total = entries.len();
    entries.truncate(limit);
    if total > limit
    {
        entries.push(format!("… {} more {more_suffix}", total - limit));
    }
    return entries;
}
