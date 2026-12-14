//! Which detected option folder a package path falls inside.

use super::normalize_path;

/// The longest detected option folder containing this path, if any.
pub(super) fn option_group_for(path: &str, option_groups: &[String]) -> Option<String>
{
    let lower = path.to_ascii_lowercase();
    return option_groups
        .iter()
        .map(|option| normalize_path(option))
        .filter(|option| {
            let option = option.to_ascii_lowercase();
            !option.is_empty()
                && (lower == option || lower.starts_with(&(option.clone() + "/")))
        })
        .max_by_key(|option| option.len());
}
