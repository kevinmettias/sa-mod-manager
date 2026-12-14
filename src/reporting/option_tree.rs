//! Flat option paths rendered as an indented tree for reports.


/// Flat option paths rendered as an indented tree: an option whose parent is
/// also an option sits one level in, so a nested choice (goal → quantity tier)
/// reads as a hierarchy instead of an undifferentiated list.
pub(crate) fn option_tree_lines(options: &[String]) -> Vec<String>
{
pub(crate)     use std::collections::BTreeSet;
    let known: BTreeSet<&str> = options.iter().map(String::as_str).collect();
    // Parents before children: a flat list can carry readme-derived options in
    // detection order, which would otherwise indent a child above its parent.
    let mut ordered: Vec<&str> = options.iter().map(String::as_str).collect();
    ordered.sort();
    let mut lines = Vec::new();
    for option in ordered
    {
        let depth = option
            .match_indices('/')
            .filter(|(index, _)| known.contains(&option[..*index]))
            .count();
        lines.push(format!("{}{}", "  ".repeat(depth), option));
    }
    return lines;
}

#[cfg(test)]
mod tests;
