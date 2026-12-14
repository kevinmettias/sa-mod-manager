
/// Index of an ordering phrase that stands on its own word boundaries, so
/// "download before" or "payload after" is not read as an instruction.
fn order_phrase_index(line: &str, phrases: &[&str]) -> Option<usize>
{
    for phrase in phrases
    {
        let mut offset = 0;
        while let Some(index) = line[offset..].find(phrase)
        {
            let start = offset + index;
            let end = start + phrase.len();
            let before = line[..start].chars().next_back();
            let after = line[end..].chars().next();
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
            offset = end;
        }
    }
    return None;
}

/// Install verbs of Russian readmes as they are written, in Cyrillic: the
/// imperative a readme addresses the player with, the informal one, and the
/// infinitive of a heading or a list ("Установка: скопировать папку ...").
const CYRILLIC_INSTALL_VERBS: [&str; 30] = [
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
fn has_cyrillic_install_verb(line: &str) -> bool
{
    return line
        .split_whitespace()
        .map(|word| trim_name_edges(word).to_lowercase())
        .any(|word| CYRILLIC_INSTALL_VERBS.contains(&word.as_str()));
}
