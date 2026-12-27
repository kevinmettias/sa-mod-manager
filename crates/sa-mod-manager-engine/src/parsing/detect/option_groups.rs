//! Option, extras, translation and conditional folders a package offers as choices.

use super::{is_superseded_folder_name, is_translation_folder_name, DETECTION_OFFSET};

/// Sentence-style conditional folders ("If you also use X add this ->") ship
/// content that applies only with another mod; it must never install by
/// default, and it is not an alternative to the main payload.
pub(crate) fn is_conditional_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with("if ")
        || lower.contains("add this if")
        || lower.contains("only if");
}

pub(crate) fn detect_option_group(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (idx, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        let is_option = is_conditional_folder_name(&lower)
            || is_superseded_folder_name(&lower)
            || is_translation_folder_name(&lower)
            || lower.contains("option")
            || lower.contains("settings")
            || lower.contains("recommended")
            || lower.contains("bonus")
            || lower.contains("compatibility")
            || has_extra_names(&lower)
            || lower == "en"
            || lower == "pt";

        if is_option
        {
            let part_count = parts.len();
            let depth =
                // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
                if lower == "optionals" || lower == "(optionals)" || lower == "en" || lower == "pt"
                {
                    idx.saturating_add(DETECTION_OFFSET).min(part_count)
                }
                else
                {
                    idx.saturating_add(1).min(part_count)
                };
            if depth > 0
            {
                let option_group = parts.get(..depth)?.join("/");
                return Some(option_group);
            }
        }
    }
    return None;
}

/// Whether a lowercased folder name speaks of extras (`Extras`, `ExtraFiles`,
/// `[Extra]`). "Extract to GTA SA folder" is the payload's wrapper, not an
/// extra, though it contains the word.
pub(super) fn has_extra_names(lower: &str) -> bool
{
    // Each piece after the first follows one "extra"; the next "extra" starts
    // with "e", so a piece cut short by it never reads as "ct".
    return lower.split("extra").skip(1).any(|after| !after.starts_with("ct"));
}
