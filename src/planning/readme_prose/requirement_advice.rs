//! Usage advice, support prose, author notes and soft statements that say need/require without naming a dependency.

/// Words that follow `need to` when the sentence is telling the user what to do
/// with the mod rather than what to install. `need to download`/`need to
/// install` stay requirements.
pub(super) const INTERACTION_VERBS: [&str; 13] = [
    "need to press", "need to click", "need to select", "need to toggle", "need to type",
    "need to enter", "need to assign", "need to play", "need to edit", "need to change",
    "need to set ", "need to open", "need to close",
];

pub(super) const SOFT: [&str; 6] = [
    "may need",
    "might need",
    "may require",
    "might require",
    "may want",
    "might want",
];

pub(super) const SUPPORT: [&str; 4] = ["need help", "need assistance", "need support", "need any help"];

pub(super) const FIRST_PERSON: [&str; 3] = ["i need", "i'll need", "we need"];

pub(super) const REDIRECTS: [&str; 4] = [
    "download the other",
    "get the other",
    "try the other",
    "use the other",
];

pub(super) const NOTES: [&str; 10] = [
    "will look like",
    "didn't install",
    "did not install",
    // "info you need to know" is reading advice, not a dependency.
    "need to know",
    // A recommendation to install another mod fixes or improves the game;
    // it is not a copy of this package's content.
    "to fix it",
    "it is recommended",
    "i recommend",
    "we recommend",
    "you should install",
    "recommend installing",
];

/// A line that says `need`/`require` but is usage advice, support prose, a
/// first-person author note, a soft "may/might" statement, a redirect to
/// another download, or ends in a bare "you need." with nothing to obtain.
/// None of those is a dependency the manager can check or the user must
/// install; copy instructions skip these lines too, so "you may want to
/// uninstall it" (whose verb contains `install`) is not a copy step.
pub(crate) fn is_requirement_advice(line: &str) -> bool
{
    // A redirect to another download ("doesn't fit? download the other one")
    // is a variant hint, not a dependency of this package.
    // Observations about a co-op partner or the player's current state
    // ("will look like he also installed this mod") describe, not instruct.
    if SOFT.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if SUPPORT.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if FIRST_PERSON.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if REDIRECTS.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if NOTES.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if INTERACTION_VERBS.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let trimmed = line.trim_end();
    let without_punctuation = trimmed.trim_end_matches(['.', '!', '?']).trim_end();
    return without_punctuation.ends_with("you need")
        || without_punctuation.ends_with("you'll need");
}
