//! Load-after and load-before phrases, and the mod name an ordering line gives.


pub(in crate::planning::analysis) const MATCH_MAX_TARGET_CHARS: usize = 60;

pub(in crate::planning::analysis) fn has_load_after_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority after", "load after", "loads after"]).is_some();
}

pub(in crate::planning::analysis) fn has_load_before_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority before", "load before", "loads before"]).is_some();
}

/// Index of an ordering phrase that stands on its own word boundaries, so
/// "download before" or "payload after" is not read as an instruction.
pub(in crate::planning::analysis) fn order_phrase_index(line: &str, phrases: &[&str]) -> Option<usize>
{
    for phrase in phrases
    {
        for (start, matched) in line.match_indices(phrase)
        {
            let Some((head, rest)) = line.split_at_checked(start) else {
                continue;
            };
            let Some(tail) = rest.strip_prefix(matched) else {
                continue;
            };
            let before = head.chars().next_back();
            let after = tail.chars().next();
            let starts_cleanly = before
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let ends_cleanly = after
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let stands_alone = starts_cleanly && ends_cleanly;
            if stands_alone
            {
                return Some(start);
            }
        }
    }
    return None;
}

pub(crate) fn load_after_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority after", "load after", "loads after"]);
}

pub(crate) fn load_before_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority before", "load before", "loads before"]);
}

/// The ordering target an instruction names: the marker's own line first (so
/// an adjacent ordering sentence in the same paragraph cannot bleed into the
/// name), falling back to the paragraph for readmes that wrap the instruction.
pub(crate) fn load_after_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_after_target_from_line(line).or_else(|| load_after_target_from_line(evidence));
}

pub(crate) fn load_before_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_before_target_from_line(line).or_else(|| load_before_target_from_line(evidence));
}

pub(in crate::planning::analysis) const SEPARATORS: [char; 10] = ['.', ',', ';', '!', '?', '(', ')', '[', ']', ':'];

/// The name an ordering line actually gives ("Load after Proper Fixes.").
/// Generic continuations ("this", "the game") and missing names yield `None`,
/// so the instruction stays evidence-only.
pub(in crate::planning::analysis) fn order_target_from_line(line: &str, markers: &[&str]) -> Option<String>
{
    for marker in markers
    {
        let Some(index) = order_phrase_index(line, &[*marker]) else {
            continue;
        };
        let Some(after_marker) = line.get(index..).and_then(|rest| rest.strip_prefix(*marker)) else {
            continue;
        };
        let tail = after_marker.trim_start_matches([' ', ':', '-', '>']);
        let target = tail
            .split(SEPARATORS)
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches(['\'', '"']);
        if target.is_empty() || target.len() > MATCH_MAX_TARGET_CHARS
        {
            continue;
        }
        let lower = target.to_ascii_lowercase();
        let generic = [
            "this",
            "the game",
            "everything",
            "everything else",
            "all mods",
            "all other mods",
            "other mods",
            "it",
            "them",
        ];
        if generic.contains(&lower.as_str())
            || crate::declared_names::is_loader_folder_word(&lower)
            || crate::declared_names::is_script_folder_word(&lower)
        {
            continue;
        }
        return Some(target.to_string());
    }
    return None;
}
