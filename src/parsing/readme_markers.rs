//! Marker phrases that turn a readme line into a compatibility statement, and
//! the generic conditional advice that must not be mistaken for one.

/// Whether a lowercased readme line declares a compatibility problem. Generic
/// conditional advice is excluded: it is not a declaration about a named mod.
pub(crate) fn has_conflict_marker(line: &str) -> bool
{
    return mentions_conflict(line) && !is_conditional_conflict_advice(line);
}

fn mentions_conflict(line: &str) -> bool
{
    return line.contains("conflict")
        || line.contains("incompatible")
        || line.contains("not compatible")
        || line.contains("do not use with")
        || line.contains("dont use with");
}

/// Conditional advice about mods in general — "If any mod causes conflict with
/// this one…", "If you find any bugs…" — is not a declaration that a named mod
/// is incompatible. Storing it as a conflict entry lets preflight accuse an
/// unrelated mod whose name shares a word with the sentence (the real Proper
/// Fixes readme says "original .ipl" and a mod id contains `original`).
pub(crate) fn is_conditional_conflict_advice(line: &str) -> bool
{
    if !line.trim_start().starts_with("if ")
    {
        return false;
    }
    let unspecific_actor = [
        "any mod",
        "another mod",
        "another one",
        "any other mod",
        "other mods",
        "this mod",
        "this one",
    ]
    .iter()
    .any(|phrase| line.contains(phrase));
    let mentions_conflict = mentions_conflict(line) || line.contains("bug");
    return unspecific_actor && mentions_conflict;
}
