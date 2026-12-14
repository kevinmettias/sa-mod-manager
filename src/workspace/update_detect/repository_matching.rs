//! Decides whether a linked GitHub repository is the mod's own from distinctive name tokens.

use super::{ModConfigJson, BTreeSet};

/// Token-length windows for matching a mod against a repo or readme.
pub(super) const MIN_STEM_CHARS: usize = 4;

pub(super) const MIN_MATCH_CHARS: usize = 5;

/// Tokens used to decide whether a linked repository could be the mod's own.
/// Generic words are dropped so a shared "pack"/"mod" never creates a match.
/// Words that never identify a mod on their own.
pub(super) const STOPWORDS: [&str; 14] = [
    "the", "and", "for", "with", "from", "pack", "packs", "mod", "mods", "final",
    "version", "manual", "gta", "gtasa",
];

pub(super) fn mod_tokens(config: &ModConfigJson) -> BTreeSet<String>
{
    let mut tokens = BTreeSet::new();
    let name = config.name.as_deref().unwrap_or("");
    for text in [config.id.as_str(), name]
    {
        for token in text.split(|character: char| !character.is_ascii_alphanumeric())
        {
            insert_token(&mut tokens, &token.to_ascii_lowercase());
        }
    }
    return tokens;
}

/// Record a distinctive token, plus its stem when it ends in `mod`.
pub(super) fn insert_token(tokens: &mut BTreeSet<String>, token: &str)
{
    if token.len() < MIN_STEM_CHARS || STOPWORDS.contains(&token)
    {
        return;
    }
    tokens.insert(token.to_string());
    if let Some(stem) = token.strip_suffix("mod")
        && stem.len() >= MIN_STEM_CHARS
    {
        tokens.insert(stem.to_string());
    }
}

pub(super) fn is_github_mod_match(tokens: &BTreeSet<String>, owner: &str, repo: &str) -> bool
{
    let candidate = format!("{owner}{repo}").to_ascii_lowercase();
    return tokens.iter().any(|token| {
        token.len() >= MIN_MATCH_CHARS && (candidate.contains(token.as_str()) || candidate == *token)
    });
}
