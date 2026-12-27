//! Install verbs and conditional or optional phrases as the readme language packs write them.

use super::trim_name_edges;

/// Install verbs of Russian readmes as they are written, in Cyrillic: the
/// imperative a readme addresses the player with, the informal one, and the
/// infinitive of a heading or a list ("Установка: скопировать папку ...").
pub(in crate::planning::analysis) const CYRILLIC_INSTALL_VERBS: [&str; 30] = [
    "скопируйте",
    "скопируй",
    "скопировать",
    "копируйте",
    "копировать",
    "переместите",
    "перемести",
    "переместить",
    "поместите",
    "помести",
    "поместить",
    "закиньте",
    "закинь",
    "закинуть",
    "киньте",
    "кинь",
    "кинуть",
    "вставьте",
    "вставь",
    "вставить",
    "распакуйте",
    "распакуй",
    "распаковать",
    "замените",
    "замени",
    "заменить",
    "перетащите",
    "перетащи",
    "установите",
    "установить",
];

/// Whether a readme line uses a Russian install verb. Readme lines are
/// lowercased for ASCII only, so a line's Cyrillic keeps its capitals
/// ("Скопируйте"); each word is lowercased here, where only the verb is
/// compared, and package names keep the spelling they are matched with.
pub(in crate::planning::analysis) fn has_cyrillic_install_verb(line: &str) -> bool
{
    return line
        .split_whitespace()
        .map(|word| trim_name_edges(word).to_lowercase())
        .any(|word| CYRILLIC_INSTALL_VERBS.contains(&word.as_str()));
}

/// "If you want" and "if you need" in the readme language packs: a step they
/// open offers its content instead of installing it, as the English phrases
/// do.
pub(in crate::planning::analysis) const LOCALIZED_CONDITIONAL_PHRASES: [&str; 13] = [
    "se quiser",
    "se você quiser",
    "caso queira",
    "se precisar",
    "caso precise",
    "si quieres",
    "si lo deseas",
    "si deseas",
    "si necesitas",
    "если хотите",
    "если нужно",
    "по желанию",
    "при желании",
];

/// "Optionally" and "(optional)" in the readme language packs.
pub(in crate::planning::analysis) const LOCALIZED_OPTIONAL_WORDS: [&str; 4] = ["opcionalmente ", "opcional ", "необязательно ", "опционально "];

/// Whether a readme line offers its step on a condition in a pack language.
/// Lowercased in full here: readme lines are lowercased for ASCII only, so a
/// Russian line keeps the capital it starts with ("По желанию").
pub(in crate::planning::analysis) fn has_localized_conditional_offer(line: &str) -> bool
{
    let lower = line.to_lowercase();
    return LOCALIZED_CONDITIONAL_PHRASES.iter().any(|phrase| lower.contains(phrase));
}

/// Where a pack-language "optionally" starts in `line`, so the step after it
/// is the one offered. `None` when lowercasing moved the line's byte offsets.
pub(in crate::planning::analysis) fn localized_optional_start(line: &str) -> Option<usize>
{
    let lower = line.to_lowercase();
    if lower.len() != line.len()
    {
        return None;
    }
    return LOCALIZED_OPTIONAL_WORDS.iter().filter_map(|word| lower.find(word)).min();
}
