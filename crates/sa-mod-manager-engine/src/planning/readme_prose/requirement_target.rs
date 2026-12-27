//! The tool, file or clean game install a need/require sentence names as the thing to obtain.

/// A three-word run of adjectives names a preset; a path target is at most 40
/// characters; a distinctive word is at least four.
pub(super) const PRESET_WORD_COUNT: usize = 3;

pub(super) const MAX_TARGET_CHARS: usize = 40;

pub(super) const PAIR_WINDOW: usize = 2;

pub(super) const MIN_DISTINCTIVE_CHARS: usize = 4;

/// The tool or file a "need/require" sentence names ("You need OpenIV to
/// install these files"), read from the original text so its case is kept.
/// Words after `to`/`for`/`the` are the purpose, not the requirement; a
/// trailing state word ("installed") is not part of the name.
pub(crate) fn requirement_target_from_raw(raw: &str) -> Option<String>
{
    return requirement_tool_from_raw(raw)
        .or_else(|| file_name_in_requirement_line(raw))
        .or_else(|| file_noun_in_requirement_line(raw));
}

pub(super) const MARKERS: [&str; 4] = ["you need ", "need ", "requires ", "require "];

pub(super) const IMPERATIVE_VERBS: [&str; 16] = [
    "download", "install", "get", "use", "try", "see", "read", "check", "open", "run",
    "click", "select", "choose", "copy", "put", "drop",
];

pub(super) fn requirement_tool_from_raw(raw: &str) -> Option<String>
{
    // An imperative verb after the marker names no object ("you need to
    // download …"); skip it so the object, when there is one, is the target.
    let lower = raw.to_ascii_lowercase();
    for marker in MARKERS
    {
        let Some(index) = lower.find(marker) else {
            continue;
        };
        let Some(rest) = index.checked_add(marker.len()).and_then(|start| raw.get(start..)) else {
            continue;
        };
        let mut words: Vec<&str> = Vec::new();
        for word in rest.split_whitespace()
        {
            // A file token is the fallback's job; keeping it here would lose
            // its extension to punctuation trimming.
            if word.contains('.')
            {
                break;
            }
            let cleaned = word.trim_matches(|character: char| {
                !character.is_alphanumeric() && character != '-' && character != '_'
            });
            if cleaned.is_empty()
            {
                continue;
            }
            let cleaned_lower = cleaned.to_ascii_lowercase();
            if IMPERATIVE_VERBS.contains(&cleaned_lower.as_str())
            {
                continue;
            }
            if is_need_stop_word(&cleaned_lower)
            {
                break;
            }
            words.push(cleaned);
            if words.len() == PRESET_WORD_COUNT
            {
                break;
            }
        }
        while words
            .last()
            .is_some_and(|word| is_trailing_requirement_noise(&word.to_ascii_lowercase()))
        {
            words.pop();
        }
        let target = words.join(" ");
        if !target.is_empty() && target.len() <= MAX_TARGET_CHARS
        {
            return Some(target);
        }
    }
    return None;
}

/// Words that end a requirement's name: what follows is the reason or a
/// qualifier, not part of the dependency.
pub(super) fn is_need_stop_word(word: &str) -> bool
{
    return matches!(
        word,
        "to" | "for"
            | "in"
            | "and"
            | "or"
            | "with"
            | "which"
            | "that"
            | "the"
            | "a"
            | "an"
            | "version"
            | "from"
            | "before"
            | "after"
            | "if"
            | "when"
            | "this"
            | "your"
            | "are"
            | "is"
            | "at"
            | "on"
            | "of"
            | "you"
            | "we"
            | "it"
            | "as"
            | "like"
    );
}

/// A state word that trails a tool name ("scripthook installed") without
/// naming anything else.
pub(super) fn is_trailing_requirement_noise(word: &str) -> bool
{
    return matches!(word, "installed" | "present" | "enabled" | "available");
}

/// Extensions a requirement sentence can name as the thing to obtain
/// (`gameconfig.xml`, a loader `.dll`), in any game.
const REQUIREMENT_FILE_EXTENSIONS: [&str; 6] = ["xml", "ini", "dat", "dll", "cfg", "txt"];

/// Whether a word with this lowercased extension names a file one can obtain:
/// a general format, or an archive, data file or plugin a package declares.
fn is_requirement_file_extension(extension: &str) -> bool
{
    let is_declared = [
        crate::settings::archive_extensions(),
        crate::settings::text_data_extensions(),
        crate::settings::data_extensions(),
    ]
    .iter()
    .any(|extensions| return extensions.iter().any(|known| return known == extension));
    return REQUIREMENT_FILE_EXTENSIONS.contains(&extension)
        || is_declared
        || crate::declared_names::has_plugin_extension(&format!(".{extension}"));
}

pub(super) fn file_name_in_requirement_line(raw: &str) -> Option<String>
{
    for word in raw.split_whitespace()
    {
        let cleaned = word.trim_matches(|character: char| {
            !character.is_alphanumeric() && character != '.' && character != '-' && character != '_'
        });
        let Some((stem, extension)) = cleaned.rsplit_once('.') else
        {
            continue;
        };
        if stem.is_empty()
        {
            continue;
        }
        let extension_lower = extension.to_ascii_lowercase();
        if is_requirement_file_extension(&extension_lower)
        {
            return Some(cleaned.to_string());
        }
    }
    return None;
}

pub(super) const ADJECTIVES: [&str; 10] = [
    "custom", "updated", "new", "old", "other", "this", "that", "the", "a", "an",
];

/// A named artifact without an extension ("download the updated custom
/// gameconfig file") still names what to obtain: the noun before `file`.
pub(super) fn file_noun_in_requirement_line(raw: &str) -> Option<String>
{
    let words: Vec<&str> = raw.split_whitespace().collect();
    for pair in words.windows(PAIR_WINDOW)
    {
        let [noun, next] = pair else
        {
            continue;
        };
        let next = next
            .trim_matches(|character: char| !character.is_alphanumeric())
            .to_ascii_lowercase();
        if next != "file"
        {
            continue;
        }
        let candidate = noun.trim_matches(|character: char| {
            !character.is_alphanumeric() && character != '-' && character != '_'
        });
        let lower = candidate.to_ascii_lowercase();
        if candidate.len() >= MIN_DISTINCTIVE_CHARS && !ADJECTIVES.contains(&lower.as_str())
        {
            return Some(format!("{candidate} file"));
        }
    }
    return None;
}

pub(super) const PHRASES: [&str; 9] = [
    "clean copy",
    "clean install",
    "clean version",
    "original copy",
    "original install",
    "vanilla copy",
    "vanilla install",
    "unmodified copy",
    "unmodified game",
];

/// A requirement for an unmodified installation ("You need a CLEAN copy of GTA
/// San Andreas") names the user's own game, not an installable package. The
/// target says what is required without pretending the manager can provide it.
pub(crate) fn clean_game_requirement(line: &str) -> Option<String>
{
    if PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return Some("clean game install".to_string());
    }
    return None;
}
