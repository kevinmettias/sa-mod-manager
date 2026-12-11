use crate::game::GameAdapterId;
use crate::reporting::file_name;

/// A three-word run of adjectives names a preset; a path target is at most 40
/// characters; a distinctive word is at least four.
const PRESET_WORD_COUNT: usize = 3;
const MAX_TARGET_CHARS: usize = 40;
const PAIR_WINDOW: usize = 2;
const MIN_DISTINCTIVE_CHARS: usize = 4;

/// Asset credit lines ("Model from: Forza 4", "Textures are from GTA V",
/// "Converted from GTA IV") are provenance, not installation requirements.
pub(crate) fn is_provenance_credit_line(line: &str) -> bool
{
    const SUBJECTS: [&str; 12] = [
        "model", "models", "texture", "textures", "sound", "sounds", "audio", "music",
        "asset", "assets", "mesh", "meshes",
    ];
    const PREFIXES: [&str; 3] = ["converted from ", "ported from ", "originally from "];
    let line = line.trim();
    if PREFIXES.iter().any(|prefix| line.starts_with(prefix))
    {
        return true;
    }
    let mut words = line.split_whitespace();
    let Some(subject) = words.next() else
    {
        return false;
    };
    let subject = subject.trim_end_matches(':').to_ascii_lowercase();
    if !SUBJECTS.contains(&subject.as_str())
    {
        return false;
    }
    let mut connector = words
        .next()
        .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    if matches!(connector.as_deref(), Some("is") | Some("are") | Some("was") | Some("were"))
    {
        connector = words
            .next()
            .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    }
    return matches!(connector.as_deref(), Some("from") | Some("by"));
}

/// Words that follow `need to` when the sentence is telling the user what to do
/// with the mod rather than what to install. `need to download`/`need to
/// install` stay requirements.
const INTERACTION_VERBS: [&str; 13] = [
    "need to press", "need to click", "need to select", "need to toggle", "need to type",
    "need to enter", "need to assign", "need to play", "need to edit", "need to change",
    "need to set ", "need to open", "need to close",
];

/// A line that says `need`/`require` but is usage advice, support prose, a
/// first-person author note, a soft "may/might" statement, a redirect to
/// another download, or ends in a bare "you need." with nothing to obtain.
/// None of those is a dependency the manager can check or the user must
/// install; copy instructions skip these lines too, so "you may want to
/// uninstall it" (whose verb contains `install`) is not a copy step.
pub(crate) fn is_requirement_advice(line: &str) -> bool
{
    const SOFT: [&str; 6] = [
        "may need",
        "might need",
        "may require",
        "might require",
        "may want",
        "might want",
    ];
    const SUPPORT: [&str; 4] = ["need help", "need assistance", "need support", "need any help"];
    const FIRST_PERSON: [&str; 3] = ["i need", "i'll need", "we need"];
    // A redirect to another download ("doesn't fit? download the other one")
    // is a variant hint, not a dependency of this package.
    const REDIRECTS: [&str; 4] = [
        "download the other",
        "get the other",
        "try the other",
        "use the other",
    ];
    // Observations about a co-op partner or the player's current state
    // ("will look like he also installed this mod") describe, not instruct.
    const NOTES: [&str; 10] = [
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

fn requirement_tool_from_raw(raw: &str) -> Option<String>
{
    const MARKERS: [&str; 4] = ["you need ", "need ", "requires ", "require "];
    // An imperative verb after the marker names no object ("you need to
    // download …"); skip it so the object, when there is one, is the target.
    const IMPERATIVE_VERBS: [&str; 16] = [
        "download", "install", "get", "use", "try", "see", "read", "check", "open", "run",
        "click", "select", "choose", "copy", "put", "drop",
    ];
    let lower = raw.to_ascii_lowercase();
    for marker in MARKERS
    {
        let Some(index) = lower.find(marker) else {
            continue;
        };
        let mut words: Vec<&str> = Vec::new();
        for word in raw[index + marker.len()..].split_whitespace()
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
fn is_need_stop_word(word: &str) -> bool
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
fn is_trailing_requirement_noise(word: &str) -> bool
{
    return matches!(word, "installed" | "present" | "enabled" | "available");
}

/// Extensions a requirement sentence can name as the thing to obtain
/// (`gameconfig.xml`, `handling.meta`, a loader `.dll`).
const REQUIREMENT_FILE_EXTENSIONS: [&str; 12] = [
    "xml", "meta", "ini", "dat", "ide", "ipl", "dll", "asi", "rpf", "img", "cfg", "txt",
];

/// A named artifact without an extension ("download the updated custom
/// gameconfig file") still names what to obtain: the noun before `file`.
fn file_noun_in_requirement_line(raw: &str) -> Option<String>
{
    const ADJECTIVES: [&str; 10] = [
        "custom", "updated", "new", "old", "other", "this", "that", "the", "a", "an",
    ];
    let words: Vec<&str> = raw.split_whitespace().collect();
    for pair in words.windows(PAIR_WINDOW)
    {
        let next = pair[1]
            .trim_matches(|character: char| !character.is_alphanumeric())
            .to_ascii_lowercase();
        if next != "file"
        {
            continue;
        }
        let candidate = pair[0].trim_matches(|character: char| {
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

fn file_name_in_requirement_line(raw: &str) -> Option<String>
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
        if REQUIREMENT_FILE_EXTENSIONS.contains(&extension_lower.as_str())
        {
            return Some(cleaned.to_string());
        }
    }
    return None;
}

/// A path target derived from a readme naming the folder itself ("copy the
/// miura folder to …\dlcpacks") is that folder inside the destination, not its
/// contents flattened into it.
pub(crate) fn target_with_named_folder(line: &str, source: Option<&str>, target: String) -> String
{
    let Some(source) = source else {
        return target;
    };
    let name = file_name(source);
    if name.is_empty()
    {
        return target;
    }
    let lower_line = line.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    // "Copy the contents of the folder X" (or "everything from X") flattens X
    // into the destination; the folder's own name is not kept. The same is true
    // when the sentence says to take the *files* from X ("Extract files from
    // folder WrapperVersion to your game folder"): the folder is a container,
    // not part of the destination path.
    let flattens_folder = lower_line.contains("contents of")
        || lower_line.contains("content of")
        || lower_line.contains("everything from")
        || lower_line.contains("all files from")
        || lower_line.contains("all the files from")
        || lower_line.contains("folders from")
        || lower_line.contains("files from")
        || lower_line.contains("file from")
        || lower_line.contains("files in")
        || lower_line.contains("files inside")
        || lower_line.contains("files within");
    if flattens_folder
    {
        return target;
    }
    // Readmes write the name on either side of the word: "the miura folder"
    // and `folder "mvisiongt"`. Quotes are not part of the name.
    let unquoted: String = lower_line
        .replace(['"', '\'', '\u{201c}', '\u{201d}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let names_folder = unquoted.contains(&format!("{lower_name} folder"))
        || unquoted.contains(&format!("folder {lower_name}"))
        || unquoted.contains(&format!("folder called {lower_name}"))
        || unquoted.contains(&format!("folder named {lower_name}"));
    if !names_folder
    {
        return target;
    }
    let lower_target = target.to_ascii_lowercase();
    if lower_target == lower_name || lower_target.ends_with(&format!("/{lower_name}"))
    {
        return target;
    }
    return format!("{target}/{name}");
}


/// Whether a trimmed line is only a download link (or begins with one), so a
/// URL on the line after an instruction continues that instruction.
pub(crate) fn is_download_link_line(line: &str) -> bool
{
    let lower = line.trim().to_ascii_lowercase();
    return lower.starts_with("http://") || lower.starts_with("https://");
}

/// Whether a readme instruction was auto-proposed or needs review.
#[derive(Clone, Copy)]
pub(crate) enum ReviewNote
{
    AutoProposed,
    NeedsReview,
}

impl ReviewNote
{
    fn is_auto(self) -> bool
    {
        return matches!(self, ReviewNote::AutoProposed);
    }
}

/// The most specific confidence reason as a parenthetical, for review/warning
/// notes: score reasons are pushed from generic to explanatory, so the last
/// one names the actual problem. An auto-proposed instruction needs none.
pub(crate) fn review_reason_note(reasons: &[String], note: ReviewNote) -> String
{
    if note.is_auto()
    {
        return String::new();
    }
    return match reasons.last()
    {
        Some(reason) => format!(" ({reason})"),
        None => String::new(),
    };
}

/// A requirement for an unmodified installation ("You need a CLEAN copy of GTA
/// San Andreas") names the user's own game, not an installable package. The
/// target says what is required without pretending the manager can provide it.
pub(crate) fn clean_game_requirement(line: &str) -> Option<String>
{
    const PHRASES: [&str; 9] = [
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
    if PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return Some("clean game install".to_string());
    }
    return None;
}

/// Whether a source folder carries the game install's own name (`GTAIV`): it
/// is dropped at the root as its contents, never nested as `<game>/<game>`.
pub(crate) fn is_game_root_folder_name(source: Option<&str>, aliases: &[String]) -> bool
{
    let Some(source) = source else
    {
        return false;
    };
    let name = file_name(source).to_ascii_lowercase();
    return aliases.iter().any(|alias| alias == &name);
}

/// Whether a name (quoted or bare) is an installer package the adapter's own
/// tool applies (`Example.oiv`).
pub(crate) fn is_installer_name(span: &str, adapter: GameAdapterId) -> bool
{
    let cleaned = span.trim_matches(|character: char| {
        !character.is_alphanumeric() && character != '.' && character != '_' && character != '-'
    });
    let Some((_, extension)) = cleaned.rsplit_once('.') else
    {
        return false;
    };
    let extension = extension.trim_matches(|character: char| !character.is_ascii_alphanumeric());
    return adapter.is_installer_package_extension(extension);
}
