//! Readme prose that mentions "need"/"require" without declaring a dependency.
//!
//! The requirement detector matches words such as `need`, so three kinds of
//! prose become false dependency insights unless they are recognised first:
//! asset credits ("Model from: Forza 4 … Need for Speed Rivals"), usage advice
//! ("you will need to press the key") and support prose ("if you need help").
use crate::game::GameAdapterId;
use crate::reporting::file_name;

/// A three-word run of adjectives names a preset; a path target is at most 40
/// characters; a distinctive word is at least four.
const PRESET_WORD_COUNT: usize = 3;
const MAX_TARGET_CHARS: usize = 40;
const PAIR_WINDOW: usize = 2;
const MIN_DISTINCTIVE_CHARS: usize = 4;

const SUBJECTS: [&str; 12] = [
    "model", "models", "texture", "textures", "sound", "sounds", "audio", "music",
    "asset", "assets", "mesh", "meshes",
];
const PREFIXES: [&str; 3] = ["converted from ", "ported from ", "originally from "];
/// Asset credit lines ("Model from: Forza 4", "Textures are from GTA V",
/// "Converted from GTA IV") are provenance, not installation requirements.
pub(crate) fn is_provenance_credit_line(line: &str) -> bool
{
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
const REDIRECTS: [&str; 4] = [
    "download the other",
    "get the other",
    "try the other",
    "use the other",
];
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

const MARKERS: [&str; 4] = ["you need ", "need ", "requires ", "require "];
const IMPERATIVE_VERBS: [&str; 16] = [
    "download", "install", "get", "use", "try", "see", "read", "check", "open", "run",
    "click", "select", "choose", "copy", "put", "drop",
];
fn requirement_tool_from_raw(raw: &str) -> Option<String>
{
    // An imperative verb after the marker names no object ("you need to
    // download …"); skip it so the object, when there is one, is the target.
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

const ADJECTIVES: [&str; 10] = [
    "custom", "updated", "new", "old", "other", "this", "that", "the", "a", "an",
];
/// A named artifact without an extension ("download the updated custom
/// gameconfig file") still names what to obtain: the noun before `file`.
fn file_noun_in_requirement_line(raw: &str) -> Option<String>
{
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

/// The first download link in an instruction line or its wrapped continuation.
/// A line that tells the user to install something it does not ship, and points
/// at a URL, is an external download rather than a package copy.
pub(crate) fn external_download_url(line: &str, continuation: Option<&str>) -> Option<String>
{
    let mut text = line.to_string();
    if let Some(continuation) = continuation
    {
        text.push(' ');
        text.push_str(continuation);
    }
    for word in text.split_whitespace()
    {
        let cleaned = without_trailing_punctuation(word.trim_start_matches(|character: char| !is_url_character(character)));
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("https://") || lower.starts_with("http://")
        {
            return Some(cleaned.to_string());
        }
    }
    return None;
}

/// Punctuation a link may hold beside letters and digits.
const URL_PUNCTUATION: &str = ":/.-_?=&";
/// Punctuation that ends a sentence; some of it may sit inside a link, but
/// at its end it is the sentence's.
const SENTENCE_END: &str = ".,:;!?";

/// A link without the sentence around its end: closing punctuation, quotes
/// and a bracket the link did not open. `.` and `?` may sit inside a URL but
/// end one only as the sentence's; a link's own `(…)` keeps its `)`.
fn without_trailing_punctuation(word: &str) -> &str
{
    let mut end = word;
    while let Some(last) = end.chars().next_back()
    {
        let closes_own_bracket = last == ')' && end.matches('(').count() >= end.matches(')').count();
        let belongs_to_link = is_url_character(last) && !SENTENCE_END.contains(last);
        if closes_own_bracket || belongs_to_link
        {
            break;
        }
        let Some(shorter) = end.strip_suffix(last) else {
            break;
        };
        end = shorter;
    }
    return end;
}

/// Words that ask the reader to make a new folder for the content.
const CREATED_FOLDER_MARKERS: [&str; 8] = [
    "create a folder called ",
    "create a folder named ",
    "create a new folder called ",
    "create a new folder named ",
    "make a folder called ",
    "make a folder named ",
    "make a new folder called ",
    "make a new folder named ",
];

/// A destination with the folder the line says to create inside it ("create a
/// folder called mycar in …/dlcpacks"): the content goes in that folder, not
/// loose in the destination. A destination already ending in it is kept.
pub(crate) fn target_with_created_folder(line: &str, target: String) -> String
{
    let Some(name) = created_folder_name(line) else {
        return target;
    };
    let lower_target = target.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    if lower_target == lower_name || lower_target.ends_with(&format!("/{lower_name}"))
    {
        return target;
    }
    if target == "."
    {
        return name;
    }
    return format!("{}/{name}", target.trim_end_matches('/'));
}

/// The name of the folder a line says to create, quoted ("enzo02") or a bare
/// word (mycar), without trailing punctuation.
fn created_folder_name(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let end = CREATED_FOLDER_MARKERS
        .iter()
        .find_map(|marker| lower.find(marker).map(|start| start + marker.len()))?;
    let rest = line.get(end..)?.trim_start();
    let name = leading_name(rest).trim();
    let is_path_like = name.contains(['/', '\\']) || name == "." || name == "..";
    return (!name.is_empty() && !is_path_like).then(|| name.to_string());
}

/// The quoted span a text starts with, or its first word without trailing
/// punctuation.
fn leading_name(text: &str) -> &str
{
    let Some(open) = text.chars().next().filter(|character| matches!(character, '"' | '\'' | '\u{201c}')) else
    {
        let word = text.split_whitespace().next().unwrap_or_default();
        return word.trim_end_matches(['.', ',', ';', ':', '!', ')']);
    };
    let inner = &text[open.len_utf8()..];
    let close = inner.find(['"', '\'', '\u{201d}']).unwrap_or(inner.len());
    return &inner[..close];
}

fn is_url_character(character: char) -> bool
{
    return character.is_alphanumeric() || URL_PUNCTUATION.contains(character);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;

    use super::{
        ReviewNote, clean_game_requirement, external_download_url, is_provenance_credit_line,
        is_requirement_advice, requirement_target_from_raw, review_reason_note,
    };

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
    use crate::prelude::{Path, PathBuf, ReadmeAction, Write, analyze_package, env, fs, unix_now};
    use zip::write::SimpleFileOptions;

    #[test]
    fn asset_credit_wording_is_recognized()
    {
        assert!(is_provenance_credit_line(
            "model from: forza 4, need for speed rivals"
        ));
        assert!(is_provenance_credit_line("textures are from gta v"));
        assert!(is_provenance_credit_line("converted from gta iv"));
        assert!(!is_provenance_credit_line(
            "you need openiv to install these files"
        ));
        assert!(!is_provenance_credit_line("models are included in this pack"));
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("create fixture zip");
        let mut zip = zip::ZipWriter::new(file);
        for (name, text) in entries
        {
            zip.start_file(*name, SimpleFileOptions::default())
                .fixture("start zip entry");
            zip.write_all(text.as_bytes()).fixture("write zip entry");
        }
        zip.finish().fixture("finish zip");
    }

    #[test]
    fn usage_advice_and_support_prose_are_not_requirements()
    {
        assert!(is_requirement_advice(
            "you will need to press the key assigned to reload"
        ));
        assert!(is_requirement_advice(
            "settings_menu.ini should contain all info you need."
        ));
        assert!(is_requirement_advice(
            "if you need help or have any questions message me"
        ));
        assert!(is_requirement_advice(
            "you may need something that disables that"
        ));
        assert!(is_requirement_advice("i need to edit their animations"));
        assert!(is_requirement_advice(
            "this version does not fit languages that need ?, download the other on mixmods"
        ));
        assert!(is_requirement_advice(
            "if you have outline_highpriority_text.cs installed, you may want to uninstall it"
        ));
        assert!(is_requirement_advice(
            "to fix it, install the improved animations pack"
        ));
        assert!(is_requirement_advice(
            "your coop partner will look like he also installed this mod in-game even if he didn't install it"
        ));
        assert!(!is_requirement_advice(
            "you need openiv to install these files"
        ));
        assert!(!is_requirement_advice("you will need scripthook installed"));
    }

    #[test]
    fn requirement_targets_name_tools_files_and_drop_state_words()
    {
        assert_eq!(
            requirement_target_from_raw("You need OpenIV to install these files").as_deref(),
            Some("OpenIV")
        );
        assert_eq!(
            requirement_target_from_raw("You need gameconfig.xml for this").as_deref(),
            Some("gameconfig.xml")
        );
        assert_eq!(
            requirement_target_from_raw(
                "You'll need scripthook installed for the latest version"
            )
            .as_deref(),
            Some("scripthook")
        );
        assert_eq!(
            requirement_target_from_raw(
                "you will need to either download a custom gameconfig.xml file"
            )
            .as_deref(),
            Some("gameconfig.xml")
        );
        assert_eq!(
            requirement_target_from_raw("languages that need ?, download the other on mixmods"),
            None,
            "a redirect verb is not a named requirement"
        );
        assert_eq!(
            requirement_target_from_raw(
                "you will need to either edit the new one or download the updated custom gameconfig file by its author"
            )
            .as_deref(),
            Some("gameconfig file"),
            "an artifact named without an extension is still the target"
        );
    }

    #[test]
    fn a_clean_game_requirement_names_the_user_install()
    {
        assert_eq!(
            clean_game_requirement("you need a clean copy of gta san andreas for installation this mod").as_deref(),
            Some("clean game install")
        );
        assert_eq!(
            clean_game_requirement("requires an unmodified game").as_deref(),
            Some("clean game install")
        );
        assert_eq!(clean_game_requirement("you need openiv to install"), None);
    }

    #[test]
    fn review_reasons_are_shown_for_non_auto_instructions()
    {
        let reasons = vec![
            "install/copy verb present".to_string(),
            "source not found".to_string(),
        ];
        assert_eq!(
            review_reason_note(&reasons, ReviewNote::NeedsReview),
            " (source not found)"
        );
        assert_eq!(review_reason_note(&reasons, ReviewNote::AutoProposed), "");
        assert_eq!(review_reason_note(&[], ReviewNote::NeedsReview), "");
    }

    #[test]
    fn external_download_links_are_found()
    {
        assert_eq!(
            external_download_url(
                "install it in gta5 / mods / update",
                Some("https://example.com/gameconfig")
            )
            .as_deref(),
            Some("https://example.com/gameconfig")
        );
        assert_eq!(
            external_download_url("see https://openiv.com/ for details.", None).as_deref(),
            Some("https://openiv.com/")
        );
        assert_eq!(
            external_download_url("copy the update folder to the game root", None),
            None
        );
    }

    #[test]
    fn an_external_download_is_a_requirement_not_a_copy()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-external-download-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("external.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "FIRST, use this mod and install it.\nhttps://example.com/gameconfig\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction
                        .target
                        .as_deref()
                        .is_some_and(|target| target.contains("example.com/gameconfig"))
            }),
            "the link becomes the requirement: {texts:?}",
            texts = report
                .readme_instructions
                .iter()
                .map(|instruction| {
                    (
                        instruction.text.as_str(),
                        instruction.action.to_string(),
                        instruction.target.as_deref(),
                    )
                })
                .collect::<Vec<_>>()
        );
        assert!(
            !report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Copy && instruction.text.contains("FIRST")
            }),
            "a download is not a copy of package content"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_download_link_after_a_resolved_copy_does_not_override_it()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-copy-with-link-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("copy-link.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Copy the preset folder to your game folder.\nhttps://example.com/extra\n",
                ),
                ("preset/settings.ini", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .expect("the copy is kept");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("preset")),
            "the named package folder stays the source: {copy_text:?}",
            copy_text = copy.text
        );
        assert!(
            !report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction
                        .target
                        .as_deref()
                        .is_some_and(|target| target.contains("example.com"))
            }),
            "a trailing link does not turn a resolved copy into a requirement"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_game_5_root_phrase_targets_the_game_root()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-gta5-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let package = root.join("remastered.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drag and drop \"mods\" folder inside your GTA 5 directory.\n",
                ),
                ("mods/x64/dlc.rpf", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .expect("the copy is parsed");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("mods")),
            "the quoted folder is the source: {copy_text:?}",
            copy_text = copy.text
        );
        assert_eq!(
            copy.target.as_deref(),
            Some("./mods"),
            "the named folder lands inside the GTA 5 root: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn prose_that_mentions_install_is_not_an_install_step()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-install-prose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("prose.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "# Your coop partner will look like he also installed this mod
Install Instructions
Copy the payload folder to the game root.
",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.action == ReadmeAction::Copy),
            "the real copy is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("coop partner") || text == &"Install Instructions"),
            "'installed' as a state and an 'Install Instructions' title are not steps: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_changelog_is_not_installation_guidance()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-changelog-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("changelog.zip");
        write_zip_package(
            &package,
            &[
                ("readme.txt", "Copy the payload folder to the game root.
"),
                (
                    "Changelog.txt",
                    "FIX: victims that needed saving no longer go missing.
Copy the old folder to the museum.
",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            texts.iter().any(|text| text.contains("payload")),
            "the readme instruction is kept: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.contains("victims") && !text.contains("museum")),
            "a changelog line is not an instruction: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn installer_ui_and_desktop_edits_are_not_copy_steps()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-installer-prose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("installer-prose.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Select the CityLights OIV file > 'Open' > 'Install'.
Extract dlclist.xml to your desktop and edit it.
Copy the payload folder to the game root.
",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            texts.iter().any(|text| text.contains("payload folder")),
            "the real copy is kept: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.contains("CityLights OIV") && !text.contains("desktop")),
            "installer UI and desktop editing are not package copies: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_loader_named_without_a_space_is_named()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-loader-name-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drop Example.asi to your game folder (you need to have Scripthook and AsiLoader installed).
",
                ),
                ("Example.asi", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let targets: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Requires)
            .filter_map(|instruction| instruction.target.as_deref())
            .collect();
        assert!(
            targets.contains(&"ASI Loader"),
            "the loader is named: {targets:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn copying_everything_from_a_folder_flattens_it()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-flatten-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let package = root.join("flatten.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Copy everything from the folder \"To GTA Root Folder\" into your GTA San Andreas directory.
",
                ),
                ("To GTA Root Folder/modloader/Plug/x.cs", "x"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .fixture("copy parsed");
        assert_eq!(
            copy.target.as_deref(),
            Some("."),
            "everything from the folder is flattened: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_game_named_folder_dropped_at_the_root_is_its_contents()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-game-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let package = root.join("trilogy.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drag & Drop the folders from mod's \"GTAIV\" folder, into your own game.
",
                ),
                ("GTAIV/pc/models/x.wdr", "x"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .fixture("copy parsed");
        assert_eq!(
            copy.target.as_deref(),
            Some("."),
            "a folder named like the game is dropped as its contents: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn an_unquoted_oiv_and_a_drag_into_an_opened_archive_are_not_copies()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-oiv-archive-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("oiv.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    r#"Just put Example.oiv into the tool.
Open resident.rpf located in \pc\audio\Sfx
Drag & drop contents of the Sounds folder into the archive.
"#,
                ),
                ("Example.oiv", "oiv"),
                ("Sounds/x.wav", "wav"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        assert!(
            report.readme_instructions.iter().all(|instruction| {
                instruction.action != ReadmeAction::Copy
                    || instruction.target.as_deref() != Some(".")
                    || instruction.source.as_deref().is_none()
            }),
            "an installer and an archive insertion are not loose copies: {:?}",
            report
                .readme_instructions
                .iter()
                .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
                .collect::<Vec<_>>()
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn advice_lines_do_not_become_dependency_instructions()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-advice-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("advice.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "In the case you want to update settings from the XML file, you will need to press the key assigned to the \"ReloadSettings\" option.\nsettings_menu.ini should contain all info you need.\nYou need OpenIV to install these files.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction.text.contains("OpenIV")
            }),
            "the real requirement is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("press the key") || text.contains("should contain")),
            "usage advice is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_credit_line_is_not_a_dependency_instruction()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-credit-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("credit.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Model from: Forza 4, Forza Horizon 2, Need for Speed Rivals\nYou need OpenIV to install these files.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction.text.contains("OpenIV")
            }),
            "the real requirement is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("Model from") || text.contains("Need for Speed")),
            "an asset credit is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
    #[test]
    fn a_link_keeps_none_of_the_sentence_around_it()
    {
        // The end of a link was trimmed only until a character a URL may hold,
        // and `.` is one: "(see https://…/mods/45?tab=files)." kept `).`, and a
        // repository linked at the end of a sentence was named `repo.`. The
        // update source stored that text as the mod's page.
        for (line, url) in a_link_keeps_none_of_the_sentence_around_it_cases()
        {
            assert_eq!(external_download_url(line, None).as_deref(), Some(url), "{line}");
        }
    }

    /// Cases for `a_link_keeps_none_of_the_sentence_around_it`, declared apart from the logic that reads them.
    fn a_link_keeps_none_of_the_sentence_around_it_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![
            (
                "Download updates (https://www.nexusmods.com/gtasanandreas/mods/45?tab=files).",
                "https://www.nexusmods.com/gtasanandreas/mods/45?tab=files",
            ),
            ("Source code: https://github.com/owner/mymod.", "https://github.com/owner/mymod"),
            ("Get it from https://example.com/file.zip!", "https://example.com/file.zip"),
            ("Is it at https://example.com/page?", "https://example.com/page"),
            ("<https://example.com/x>", "https://example.com/x"),
            ("See https://en.wikipedia.org/wiki/Mod_(video_games) for more", "https://en.wikipedia.org/wiki/Mod_(video_games)"),
            ("see https://openiv.com/ for details.", "https://openiv.com/"),
        ];
    }
}
