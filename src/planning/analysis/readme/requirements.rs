//! Requirement and incompatibility statements in a readme line, and the conflict instructions they imply.

use super::{ReadmeInstructionContext, ReadmeInstruction, ReadmeAction, CLEO_TEXT_CONFIDENCE, has_cleo_mention, has_modloader_mention};

/// A list item under a paragraph that declares incompatibilities. The item
/// names the thing, the paragraph states the rule, so the evidence carries
/// both: `* Nude Mod` alone reads as an accusation the author never wrote.
pub(in crate::planning::analysis) fn inherited_conflict_instruction(
    context: &ReadmeInstructionContext<'_>,
    clause: Option<&str>,
) -> ReadmeInstruction
{
    let item = context.text.trim();
    let text = match clause
    {
        Some(clause) if !clause.is_empty() => format!("{item} — {clause}"),
        _ => item.to_string(),
    };
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: ReadmeAction::Conflict,
        source: None,
        target: None,
        confidence: CLEO_TEXT_CONFIDENCE,
        normalized_text: text.to_ascii_lowercase(),
        text,
        confidence_reasons: vec!["incompatibility inherited from the paragraph".to_string()],
    };
}

pub(in crate::planning::analysis) const MATCH_WINDOW_BEFORE_CHARS: usize = 80;

pub(in crate::planning::analysis) fn requirement_target_from_line(line: &str, raw: &str) -> Option<String>
{
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_modloader_mention(line)
    {
        return Some("Mod Loader".to_string());
    }
    if line.contains("asi loader") || line.contains("asiloader")
    {
        return Some("ASI Loader".to_string());
    }
    if line.contains("scripthook") || line.contains("script hook")
    {
        return Some("ScriptHook".to_string());
    }
    if line.contains("silentpatch") || line.contains("silent patch")
    {
        return Some("SilentPatch".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if line.contains("1 0 exe")
        || line.contains("original exe")
        || line.contains("hoodlum exe")
        || line.contains("us 1 0")
    {
        return Some("GTA SA 1.0 executable".to_string());
    }
    if let Some(target) = crate::planning::readme_prose::clean_game_requirement(line)
    {
        return Some(target);
    }
    return crate::planning::readme_prose::requirement_target_from_raw(raw);
}

pub(in crate::planning::analysis) const NEGATED_PHRASES: [&str; 15] = [
    "not needed",
    "no need",
    "don't need",
    "dont need",
    "do not need",
    "doesn't need",
    "does not need",
    "isn't needed",
    "is not needed",
    "aren't needed",
    "are not needed",
    "not required",
    "isn't required",
    "is not required",
    "without needing",
];

/// A requirement marker inside a negated clause ("no additional mod … is
/// needed") states the opposite: nothing has to be installed.
pub(in crate::planning::analysis) fn has_negated_requirement(line: &str) -> bool
{
    if NEGATED_PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let Some(needed_at) = line.find("needed") else {
        return false;
    };
    // The window is counted in bytes; it starts at the first whole character
    // inside it, or a character outside ASCII straddling its start would be
    // cut through (and reading the readme would panic).
    let window_start = (needed_at.saturating_sub(MATCH_WINDOW_BEFORE_CHARS)..=needed_at)
        .find(|index| line.is_char_boundary(*index))
        .unwrap_or(needed_at);
    let window = &line[window_start..needed_at];
    let before_is_negated = window.contains(" no ")
        || window.ends_with("no ")
        || window.contains("without ");
    return before_is_negated || line.trim_start().starts_with("no ");
}

pub(in crate::planning::analysis) fn has_requirement(line: &str) -> bool
{
    return line.contains("requires")
        || line.contains("require ")
        || line.contains("requirement")
        || line.contains("dependencies")
        || line.contains("dependency")
        || line.contains("needed")
        || line.contains("need ")
        || line.contains("must have")
        || line.contains("you need")
}

/// Whether a compatibility paragraph declares named incompatibilities, so its
/// list items inherit the meaning ("These mods are NOT compatible with X:").
pub(crate) fn has_incompatibility_declaration(paragraph: &str) -> bool
{
    return paragraph.contains("not compatible") || paragraph.contains("incompatible");
}

/// The line of a compatibility paragraph that actually declares the
/// incompatibility. A list item inheriting that meaning must quote the author's
/// warning (`WARNING Incompatible with German version!`), not only its own label
/// (`* Nude Mod`), or the conflict reads as if the label were the accusation.
pub(crate) fn paragraph_incompatibility_clause(paragraph: &str) -> Option<String>
{
    for line in paragraph.lines()
    {
        let lower = line.to_ascii_lowercase();
        if lower.contains("not compatible") || lower.contains("incompatible")
        {
            return Some(line.trim().to_string());
        }
    }
    return None;
}
