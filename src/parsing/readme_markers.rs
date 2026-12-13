//! Marker phrases that turn a readme line into a compatibility statement, and
//! the generic conditional advice that must not be mistaken for one.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
/// Whether a lowercased readme line declares a compatibility problem. Generic
/// conditional advice is excluded: it is not a declaration about a named mod.
pub(crate) fn has_conflict_marker(line: &str) -> bool
{
    return has_conflict_mention(line) && !is_conditional_conflict_advice(line);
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
    let has_conflict_mention = has_conflict_mention(line) || line.contains("bug");
    return unspecific_actor && has_conflict_mention;
}

fn has_conflict_mention(line: &str) -> bool
{
    return line.contains("conflict")
        || line.contains("incompatible")
        || line.contains("not compatible")
        || line.contains("do not use with")
        || line.contains("dont use with");
}
