//! Classifying a text line as title-shaped, instruction-shaped, mojibake or prose.

pub(super) const MIN_PROSE_LINE_CHARS: usize = 3;

pub(super) const MAX_PROSE_LINE_CHARS: usize = 90;

pub(super) const MAX_TITLE_WORDS: usize = 12;

pub(super) const MIN_PROSE_WORDS: usize = 4;

pub(super) const PROSE_LETTER_PERCENT: usize = 75;

pub(super) const ALPHANUMERIC_PERCENT: usize = 65;

pub(super) const PERCENT_DENOMINATOR: usize = 100;

pub(super) const MAX_DESCRIPTION_CHARS: usize = 400;

pub(super) const SUSPICIOUS_CHAR_MULTIPLIER: usize = 4;

pub(super) const LATIN1_EXTENDED_FIRST: u32 = 0xC0;

pub(super) const LATIN1_EXTENDED_LAST: u32 = 0xFF;

/// How a line begins that tells what to do with a mod, or when, and not what it
/// is. In lower case, in the languages that most readmes come in.
const HOW_TO_BEGINNINGS: [&str; 46] = [
    "attention", "by default", "change the ", "choose ", "coloque ", "configure ", "copie ", "copy ", "delete ", "don't ",
    "do not ", "drag and drop", "extract ", "exctract ", "extraia ", "feel free", "go to", "if you", "install ", "just ", "make sure",
    "mova ", "move ", "navigate", "not required", "note ", "note:", "open ", "optional", "place ", "please ", "put ", "recommended ",
    "remember", "rename ", "replace ", "run ", "select ", "step ", "transfer ", "type ", "unpack ", "unzip ", "you can ", "you may ", "you need ",
];

/// What a line speaks of when it is about files that are put somewhere.
const HOW_TO_WORDS: [&str; 7] = [" folder", " pasta ", " папк", ".ini", "you need to", "you must ", "\\"];

/// Words that a sentence has and a name does not.
const VERBS: [&str; 18] = [
    "is", "are", "was", "were", "will", "can", "may", "must", "should", "has", "have", "does", "works", "needs", "adds", "makes", "comes", "requires",
];

/// From this many words on, a line can be a sentence.
const SENTENCE_WORDS: usize = 4;

/// Whether a line says something, where the name of a mod only names it.
pub(super) fn is_sentence_shaped(line: &str) -> bool
{
    let words: Vec<String> = line.split_whitespace().map(str::to_lowercase).collect();
    if words.len() < SENTENCE_WORDS
    {
        return false;
    }
    return line.ends_with(['.', ';', ',', '!', '?'])
        || line.contains(['"', '\u{201c}', '\u{201d}'])
        || words.iter().any(|word| return VERBS.contains(&word.as_str()));
}

/// `Jump fix: Junior_Djjr`: a word or two and who or what they stand for. That
/// is a line of credits, not a name.
pub(super) fn is_credit_shaped(line: &str) -> bool
{
    return line.split_once(": ").is_some_and(|(label, _)| return label.split_whitespace().count() <= 2);
}

/// Whether a lowercased line names a file of a game's text data, by its
/// extension (`.ide`).
fn has_text_data_file_mention(lower: &str) -> bool
{
    return crate::settings::text_data_extensions()
        .iter()
        .any(|extension| return lower.contains(&format!(".{extension}")));
}

pub(super) fn is_readme_title_shaped(line: &str) -> bool
{
    let count = line.chars().count();
    if !(MIN_PROSE_LINE_CHARS..=MAX_PROSE_LINE_CHARS).contains(&count)
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || line.chars().next().is_none_or(|first| !first.is_uppercase())
    {
        return false;
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    if !(1..=MAX_TITLE_WORDS).contains(&words.len())
    {
        return false;
    }
    let alphanumeric = line
        .chars()
        .filter(|character| character.is_alphanumeric())
        .count();
    let whitespace = line.chars().filter(|character| character.is_whitespace()).count();
    if alphanumeric.saturating_add(whitespace)
        < count.saturating_mul(PROSE_LETTER_PERCENT) / PERCENT_DENOMINATOR
    {
        return false;
    }
    let lower = line.to_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("://")
        || lower.contains("http")
        || lower.contains('=')
        || lower.contains("-----")
        || lower.contains("install")
        || lower.contains("how to")
        || lower.contains("what is")
        || lower.contains("requirements")
        || lower.contains("changelog")
        || lower.contains("credits")
        || lower.contains("autor")
        || lower.contains("author")
        || lower.contains("benutzer")
        || lower.contains("visa")
        || lower.contains("ignore any step")
        || lower.contains("instruction")
        || lower.contains("play with")
        || lower.contains("you can")
        || lower.contains("you need")
        || lower.contains("if you")
        || lower.contains("attention")
        || lower.contains("just by")
        || lower.contains('\\')
        || lower.contains(".dat")
        || has_text_data_file_mention(&lower)
        || lower.contains("folder")
        || lower.starts_with("you ")
        || lower.starts_with("attention")
        || lower.starts_with("note ")
        || lower.starts_with("please ")
        || lower.starts_with("if ")
        || lower.starts_with("this ")
        || lower.contains("webmoney")
        || lower.contains("wmz")
        || lower.contains("donation")
        || lower.contains("paypal")
        || lower.contains("qiwi")
        || lower.starts_with("use ")
        || lower.ends_with(':')
        || lower.starts_with("version")
        || lower.starts_with("author")
        || lower.starts_with("other ")
        || lower.starts_with("credits")
        || lower.starts_with("your ")
        || lower.starts_with("der ")
        || lower.starts_with("auf der ")
        || is_instruction_shaped(&lower)
        || is_mojibake_shaped(line)
        || is_sentence_shaped(line)
        || is_credit_shaped(line)
    {
        return false;
    }
    // Card numbers, timestamps and other digit dumps are not names.
    if words
        .iter()
        .filter(|word| word.chars().all(|character| character.is_ascii_digit()))
        .count()
        >= MIN_PROSE_LINE_CHARS
    {
        return false;
    }
    return true;
}

/// Whether a description, which may have many sentences, begins by telling what to do.
pub(super) fn is_instruction_first(description: &str) -> bool
{
    let first = description.split_once(". ").map_or(description, |(first, _)| return first);
    return is_instruction_shaped(&first.to_lowercase());
}

/// `2) Copy it`, `3. Start the game`: a step of a list.
fn is_numbered(line: &str) -> bool
{
    let rest = line.trim_start_matches(|letter: char| return letter.is_ascii_digit());
    return rest.len() < line.len() && (rest.starts_with(". ") || rest.starts_with(')'));
}

pub(super) fn is_instruction_shaped(lower: &str) -> bool
{
    let trimmed = lower.trim_start();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if is_numbered(trimmed)
        || HOW_TO_BEGINNINGS.iter().any(|beginning| return trimmed.starts_with(beginning))
        || HOW_TO_WORDS.iter().any(|words| return trimmed.contains(words))
        || trimmed.contains("instruction")
        || trimmed.contains("инструкция")
        || trimmed.contains("пошаговая")
        || trimmed.starts_with("author")
        || trimmed.starts_with("other ")
        || trimmed.starts_with("seite des autors")
        || trimmed.starts_with("der autor")
        || trimmed.starts_with("author:")
    {
        return true;
    }
    return false;
}

/// cp1251/UTF-8 mix-ups show up as runs of Latin-1 supplement characters
/// (`Ã`, `Ã‘`, `Ãƒ`) rather than real Cyrillic or accented words.
pub(super) fn is_mojibake_shaped(line: &str) -> bool
{
    let count = line.chars().count();
    if count == 0
    {
        return false;
    }
    let suspicious = line
        .chars()
        .filter(|character| matches!(*character as u32, LATIN1_EXTENDED_FIRST..=LATIN1_EXTENDED_LAST))
        .count();
    return suspicious.saturating_mul(SUSPICIOUS_CHAR_MULTIPLIER) > count;
}

/// Readmes are full of ASCII banners, separator rules, file lists and install
/// recipes. A line earns a place in the description only when it is mostly
/// words, has several of them, and does not read like a command or a URL.
pub(super) fn is_prose_shaped(line: &str, minimum_chars: usize) -> bool
{
    let count = line.chars().count();
    if count < minimum_chars || count > MAX_DESCRIPTION_CHARS
    {
        return false;
    }
    let alphanumeric = line
        .chars()
        .filter(|character| character.is_alphanumeric())
        .count();
    let whitespace = line.chars().filter(|character| character.is_whitespace()).count();
    if alphanumeric.saturating_add(whitespace) < count.saturating_mul(ALPHANUMERIC_PERCENT) / PERCENT_DENOMINATOR
    {
        return false;
    }
    let words = line.split_whitespace().count();
    if words < MIN_PROSE_WORDS
    {
        return false;
    }
    let lower = line.to_lowercase();
    let mentions_loader_path = crate::declared_names::loader_component_words().iter().any(|word| {
        return lower.contains(&format!("{word}/")) || lower.contains(&format!("{word}\\"));
    });
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("://")
        || lower.contains("youtube.com")
        || lower.contains("sharemods")
        || lower.contains("webmoney")
        || lower.contains("wmz")
        || lower.contains("visa")
        || lower.contains("donation")
        || lower.contains("paypal")
        || lower.contains("qiwi")
        || lower.contains(".dll")
        || crate::declared_names::component_suffix_mentioned(&lower, "plugin")
        || mentions_loader_path
    {
        return false;
    }
    let first = line.chars().next().unwrap_or(' ');
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if !first.is_alphanumeric() && first != '"' && first != '\''
    {
        return false;
    }
    return true;
}
