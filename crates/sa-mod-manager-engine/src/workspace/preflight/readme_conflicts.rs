//! Incompatibilities a package's own readme names, matched against the other enabled mods.

use super::{ReadmeConflictEntry, PreflightOutcome, ProfileJson, read_mod_config_json, is_conditional_conflict_advice, BTreeSet};

/// A distinctive readme token is at least this long.
pub(super) const MIN_TOKEN_CHARS: usize = 4;

/// Words too generic to identify a mod in an author's incompatibility line;
/// matching them would warn about unrelated mods.
pub(super) const GENERIC_README_CONFLICT_WORDS: [&str; 19] = [
    "with", "from", "version", "latest", "other", "files", "file", "folder", "mods", "mod",
    "the", "and", "preset", "presets", "shader", "shaders", "settings",
    "first", "main",
];

/// Whether a word says nothing about which mod is meant: one of the words above, or the name of a
/// graphics tool, which every preset for it has.
fn is_generic_word(word: &str) -> bool
{
    return GENERIC_README_CONFLICT_WORDS.contains(&word)
        || crate::capabilities::vocabulary::graphics_overlays()
            .iter()
            .any(|overlay| return overlay.name.eq_ignore_ascii_case(word));
}

pub(super) struct EnabledModFacts
{
    pub(super) id: String,
    pub(super) name: Option<String>,
    pub(super) conflicts: Vec<ReadmeConflictEntry>,
}

/// The package's own readme can name mods it considers incompatible. Compare
/// each author line with the other enabled mods and warn on a plausible name
/// match, carrying the author's line as evidence; the manager cannot know
/// whether every variant/version mentioned is present, so this is a warning.
pub(super) fn push_readme_conflict_warnings(outcome: &mut PreflightOutcome, profile: &ProfileJson)
{
    let mut mods = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        mods.push(EnabledModFacts {
            id: config.id,
            name: config.name,
            conflicts: config.readme_conflicts,
        });
    }
    for owner in &mods
    {
        push_owner_readme_conflicts(outcome, owner, &mods);
    }
}

pub(super) fn push_owner_readme_conflicts(
    outcome: &mut PreflightOutcome,
    owner: &EnabledModFacts,
    mods: &[EnabledModFacts],
)
{
    for conflict in &owner.conflicts
    {
        let text = conflict_match_text(&conflict.text);
        let line = text.to_ascii_lowercase();
        // A config imported before the classifier learned this distinction may
        // still carry generic advice; never accuse a mod named by coincidence.
        if is_conditional_conflict_advice(&line)
        {
            continue;
        }
        for other in mods.iter().filter(|other| other.id != owner.id)
        {
            if !has_readme_conflict_name(&line, other, owner)
            {
                continue;
            }
            outcome.warnings.push(format!(
                "`{}` readme lists `{}` as incompatible: {} ({}); disable one or review the mod's instructions",
                owner.id, other.id, conflict.text, conflict.evidence
            ));
        }
    }
}

/// The part of a stored conflict entry that can name another mod. Entries
/// combine the bullet with the rule that declared it (`* Nude Mod — ## WARNING
/// Incompatible with German version!`). A warning/note rule describes the
/// bullet's own property, so only the rule's object names a mod; matching the
/// bullet too would accuse every mod that shares its words. List-shaped rules
/// ("These mods are NOT compatible with this preset:") keep the whole entry,
/// because there the bullet is the named target.
pub(super) fn conflict_match_text(text: &str) -> &str
{
    let Some((_label, rule)) = text.split_once(" — ") else {
        return text;
    };
    let rule_head = rule
        .trim_start()
        .trim_start_matches(['#', '!'])
        .trim_start()
        .to_ascii_lowercase();
    let warning_rule = rule_head.starts_with("warning")
        || rule_head.starts_with("note")
        || rule_head.starts_with("caution");
    return if warning_rule { rule } else { text };
}

pub(super) fn has_readme_conflict_name(
    line: &str,
    other: &EnabledModFacts,
    owner: &EnabledModFacts,
) -> bool
{
    // A token the author uses to name their own mod is the sentence's subject,
    // not a named target: "RoSA is not compatible with servers that modify the
    // map" must not accuse every mod whose name also contains RoSA.
    let subject_tokens = distinctive_tokens(owner);
    if has_tokens_mentioned_in_line(line, &other.id, &subject_tokens)
    {
        return true;
    }
    return other
        .name
        .as_deref()
        .is_some_and(|name| has_tokens_mentioned_in_line(line, name, &subject_tokens));
}

/// The tokens of a mod's id and name that can meaningfully name a mod: long
/// enough to be distinctive, not numeric, not generic mod vocabulary.
pub(super) fn distinctive_tokens(facts: &EnabledModFacts) -> BTreeSet<String>
{
    let sources = std::iter::once(&facts.id).chain(facts.name.as_ref());
    let mut tokens = BTreeSet::new();
    for source in sources
    {
        for token in source
            .to_ascii_lowercase()
            .split(|character: char| !character.is_ascii_alphanumeric())
        {
            let distinctive = token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !is_generic_word(token);
            if distinctive
            {
                tokens.insert(token.to_string());
            }
        }
    }
    return tokens;
}

/// Whether any distinctive token of `haystack` appears as a whole word in the
/// lowercased line. Numeric fragments, short words and generic mod vocabulary
/// are ignored, so "other ENB preset" cannot accuse every ENB mod.
pub(super) fn has_tokens_mentioned_in_line(line: &str, haystack: &str, subject_tokens: &BTreeSet<String>) -> bool
{
    let words: BTreeSet<&str> = line
        .split(|character: char| !character.is_alphanumeric())
        .collect();
    let lower = haystack.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_alphanumeric())
        .any(|token| {
            token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !is_generic_word(token)
                && !subject_tokens.contains(token)
                && words.contains(token)
        });
}
