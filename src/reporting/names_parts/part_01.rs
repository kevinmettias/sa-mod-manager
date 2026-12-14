/// Adjacent-token checks compare pairs.
const PAIR_WINDOW: usize = 2;


const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3600;
const SECONDS_PER_DAY: u64 = 86_400;
const CIVIL_EPOCH_OFFSET_DAYS: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;
const DAYS_BEFORE_ERA: i64 = 146_096;
const FOUR_YEAR_CORRECTION_DAYS: i64 = 1460;
const CENTURY_CORRECTION_DAYS: i64 = 36524;
const DAYS_PER_COMMON_YEAR: i64 = 365;
const YEARS_PER_ERA: i64 = 400;
const YEARS_PER_CENTURY: i64 = 100;
const LEAP_YEAR_DIVISOR: i64 = 4;
const MONTH_FORMULA_MULTIPLIER: i64 = 5;
const MONTH_FORMULA_OFFSET: i64 = 2;
const MONTH_FORMULA_DIVISOR: i64 = 153;
const MARCH_BASED_MONTH_COUNT: i64 = 10;
const JANUARY_FEBRUARY_SHIFT: i64 = 3;
const MARCH_BASED_YEAR_END_SHIFT: i64 = 9;
const FEBRUARY_MONTH: u32 = 2;
const BYTE_UNIT_SCALE: f64 = 1024.0;
pub(crate) fn normalize_path(path: &str) -> String
{
    return path.replace('\\', "/").trim_matches('/').to_string();
}

/// Whether `path`, joined onto a folder, stays inside it: a non-empty
/// relative path made only of plain names. Refusing just absolute paths and
/// `..` is not enough on Windows, where `\Windows\x` (from the drive root)
/// and `D:x` (a drive) are neither, yet joining either replaces the folder.
pub(crate) fn is_contained_relative_path(path: &str) -> bool
{
    return !path.trim().is_empty()
        && std::path::Path::new(path)
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_) | std::path::Component::CurDir));
}

/// A relative path (`--game .`, `modloader\Live Mod`) as the absolute one it
/// names from the working folder now; an absolute path is kept exactly as
/// given. A path the manager records (a game root in a journal, a package in
/// `mod.json`) is read again later, often from another working folder, where a
/// relative one names other files.
pub(crate) fn absolute_path(path: std::path::PathBuf) -> std::path::PathBuf
{
    // condition-operand: allow: the operand is one yes-or-no question about the path or state it names; a predicate would hold the identical chain one call away from the reader
    if path.is_absolute() || path.as_os_str().is_empty()
    {
        return path;
    }
    return std::path::absolute(&path).unwrap_or(path);
}

/// Whether two game-relative paths name one file. The games resolve their
/// files without regard to case or slash direction, so `Data\Settings.ini`
/// and `data/settings.ini` are the same file.
pub(crate) fn is_same_game_path(left: &str, right: &str) -> bool
{
    // Case folded beyond ASCII, as NTFS folds it: `ДАННЫЕ/x.ini` and
    // `данные/x.ini` are one file.
    let left = normalize_game_file_path(left).to_lowercase();
    return left == normalize_game_file_path(right).to_lowercase();
}

/// A path to a file in the game folder in one spelling: forward slashes and no
/// empty or `.` segments, so `./data/x.ini`, `data//x.ini` and `data\x.ini` all
/// read `data/x.ini`. Case is kept; [`is_same_game_path`] ignores it.
pub(crate) fn normalize_game_file_path(path: &str) -> String
{
    return path
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>()
        .join("/");
}

pub(crate) fn file_name(path: &str) -> &str
{
    return path.rsplit('/').next().unwrap_or(path);
}

pub(crate) fn is_parenthesized_name(name: &str) -> bool
{
    let trimmed = name.trim();
    return trimmed.starts_with('(') && trimmed.ends_with(')');
}

/// The alphanumeric-only lowercase form of a name, so "Wheel Detach" and
/// "WheelDetach" compare equal.
pub(crate) fn compact_name(name: &str) -> String
{
    return name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_lowercase())
        .collect();
}

/// Whether `path` is `folder` or lies inside it, comparing normalized,
/// case-insensitive paths.
pub(crate) fn is_path_under_folder(path: &str, folder: &str) -> bool
{
    let path = normalize_path(path).trim_end_matches('/').to_ascii_lowercase();
    let folder = normalize_path(folder).trim_end_matches('/').to_ascii_lowercase();
    return path == folder || path.starts_with(&format!("{folder}/"));
}

/// A one-letter drive prefix (`x:`) in a readme-written path.
pub(crate) fn is_drive_segment(segment: &str) -> bool
{
    let mut characters = segment.chars();
    let letter = characters.next();
    let colon = characters.next();
    return letter.is_some_and(|character| character.is_ascii_alphabetic())
        && colon == Some(':')
        && characters.next().is_none();
}

/// A changelog describes what changed; it is not installation guidance, so its
/// lines are not parsed into instructions even though it ships as a text
/// document beside the readme.
pub(crate) fn is_change_log_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    return lower.contains("changelog")
        || lower.contains("change log")
        || lower.contains("patch notes")
        || lower.contains("release notes")
        || lower.contains("version history");
}

pub(crate) fn is_readme_name(name: &str) -> bool
{
    // Lowercased beyond ASCII: `Инструкция` is matched as `инструкция`.
    let lower = name.trim().to_lowercase();
    // License text is never installation guidance. GPL prose contains both
    // "installation" and "incompatible", so reading it as a readme invents
    // requirements and conflicts the author never wrote.
    if is_legal_document_name(&lower)
    {
        return false;
    }
    // A readme is a text document. A binary payload whose name happens to
    // contain "install" (e.g. `Install.oiv`, `Install.dll`) must not be
    // swallowed as documentation; it is the payload and must surface as a
    // manual step instead.
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    if extension.is_some_and(|extension| !is_text_document_extension(extension))
    {
        return false;
    }
    return lower.contains("readme")
        || lower.contains("read me")
        || lower.contains("read-me")
        || lower.contains("leiame")
        || lower.contains("leia me")
        || lower.contains("leia-me")
        || lower.contains("install")
        || lower.contains("instruction")
        || is_localized_readme_name(&lower)
        || lower.contains("changelog")
        || lower.contains("compatibility")
        // Packages often ship the author's incompatibility list as its own
        // document (`Incompatible Mods.txt`, `Incompatibilities.txt`); it is
        // guidance, not payload.
        || lower.contains("incompatib")
        // A standalone "read" is instructions too: real packages name their
        // critical notes `ENB Files (READ or nothing will work!).txt`.
        || lower
            .split(|character: char| !character.is_alphanumeric())
            .any(|word| word == "read")
        || lower.contains("bugs")
        || lower.contains("misc")
        || lower.ends_with(".url");
}

/// Extensions whose files are read as text: the document formats the readme
/// parser understands, plus plain-text notes.
fn is_text_document_extension(extension: &str) -> bool
{
    return matches!(
        extension,
        "txt" | "text" | "md" | "markdown" | "rtf" | "html" | "htm" | "nfo" | "url"
    );
}

/// Whether a lowercased name is a readme or install notes in a language mods
/// ship in besides English and Portuguese (`Leia-me` above).
fn is_localized_readme_name(lower: &str) -> bool
{
    return LOCALIZED_README_WORDS.iter().any(|word| lower.contains(word));
}

/// Readme and instruction words, lowercased: Russian (Инструкция, Установка,
/// Прочти, Читать), Spanish (Léeme, Instrucciones), German (Liesmich), French
/// (Lisez-moi), Italian (Leggimi), Polish (Przeczytaj, Instrukcja), Portuguese
/// instructions (Instruções) and Turkish (Beni oku).
const LOCALIZED_README_WORDS: [&str; 18] = [
    "инструкц", "установк", "прочти", "прочитай", "читать", "читай", "léeme", "leeme", "instrucc",
    "liesmich", "lies mich", "lisez-moi", "lisezmoi", "leggimi", "przeczytaj", "instrukcj", "instruç", "beni oku",
];

/// Whether a file name is a text document the readme scanner can read. Used to
/// probe documents whose names carry no readme keyword.
pub(crate) fn is_text_document_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    return extension.is_some_and(is_text_document_extension);
}

/// Legal text a package ships beside its payload (GNU GPL, EULA, COPYING).
/// These files describe distribution rights, not installation, so no readme
/// rule may treat their prose as instructions.
pub(crate) fn is_legal_document_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    let stem = lower
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(&lower);
    return stem
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .any(is_legal_file_token);
}

fn is_legal_file_token(token: &str) -> bool
{
    return token.starts_with("licens") || token.starts_with("licenc")
        || token == "copying"
        || token == "copyright"
        || token == "eula"
        || token == "agpl"
        || token == "lgpl"
        || token == "gpl"
        || token.starts_with("gplv");
}

/// A path that is an uninstall/revert artifact rather than install content.
/// Mod packages commonly pair an installer with an uninstaller, and an
/// `Uninstall/` folder holds the game's original files; installing those would
/// undo the mod, so they are reported as removal steps, never as payload.
pub(crate) fn is_uninstall_path(path: &str) -> bool
{
    return path
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .any(is_uninstall_name);
}

/// One path segment named as an uninstaller: whole tokens, so `Uninstall`,
/// `Uninstaller.oiv` and `Uninstall/popcycle.dat` match while a name that
/// merely contains the letters does not.
fn is_uninstall_name(segment: &str) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| matches!(token, "uninstall" | "uninstaller"));
}

/// Filesystem metadata a package happens to carry (Windows folder settings,
/// thumbnails, macOS markers). Never payload and never documentation.
pub(crate) fn is_system_metadata_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    return matches!(
        lower.as_str(),
        "desktop.ini" | "thumbs.db" | ".ds_store" | ".gitkeep" | ".keep"
    );
}

/// Whether a package path is something the operating system added rather than
/// the mod's author: anything under a macOS `__MACOSX/` resource-fork folder,
/// an AppleDouble `._name` file, a Finder custom folder icon (`Icon` and a
/// carriage return, a name Windows cannot even create), or folder metadata
/// ([`is_system_metadata_name`]). None of it is ever content, documentation or
/// a setting, whatever its extension (`._speed.cs` is not a CLEO script).
pub(crate) fn is_os_metadata_path(path: &str) -> bool
{
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').filter(|segment| !segment.is_empty()).collect();
    if segments.iter().any(|segment| segment.eq_ignore_ascii_case("__MACOSX"))
    {
        return true;
    }
    return segments
        .last()
        .is_some_and(|name| {
            return name.starts_with("._") || *name == "Icon\r" || is_system_metadata_name(name);
        });
}

/// Folder names whose contents are documentation or examples rather than
/// installable payload. Whole tokens are matched, so a real mod folder such as
/// `ExampleMod` is not caught but `advanced_plugin_management_example` is.
pub(crate) fn is_documentation_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| {
            matches!(
                token,
                "example"
                    | "examples"
                    | "sample"
                    | "samples"
                    | "template"
                    | "templates"
                    | "docs"
                    | "documentation"
            )
        });
}

/// A folder that offers translations (`Translation`, `(translation)`,
/// `Localization`, Portuguese `Tradução`). The language folders inside are the
/// choices; the container itself must not install by default.
pub(crate) fn is_translation_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let trimmed = lower.trim_matches(|character: char| !character.is_alphanumeric());
    return matches!(
        trimmed,
        "translation"
            | "translations"
            | "localization"
            | "localisation"
            | "tradução"
            | "traduções"
            | "traducao"
            | "traducoes"
            | "languages"
            | "lang"
    );
}

/// A folder that is exactly a superseded-version word (`Old`, `(old)`,
/// `Older`, `Previous`, `Outdated`, `Legacy`). Unlike a versioned reference
/// tree (`Old Versions`) or a backup, this offers the previous build as a
/// choice, so callers treat it as an option rather than documentation.
pub(crate) fn is_superseded_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    return tokens.len() == 1
        && matches!(tokens[0], "old" | "older" | "previous" | "outdated" | "legacy");
}

/// Folder names holding superseded or copied material rather than install
/// content: an `Old Versions` tree offers a downgrade as if it were a choice,
/// and a `Backup` folder is a stale copy. A caller that knows the folder is
/// explicitly optional (an `Optionals/…/Older versions` entry) keeps it.
pub(crate) fn is_reference_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    // `Old Versions`, `Previous Versions`, and the abbreviated `Old ver. 1.9.3`
    // all name a superseded tree.
    if has_superseded_version_prefix(&tokens)
    {
        return true;
    }
    return tokens
        .iter()
        .any(|token| matches!(*token, "backup" | "backups"));
}

/// Whether a name's first two tokens are a superseded word and a version word.
fn has_superseded_version_prefix(tokens: &[&str]) -> bool
{
    let is_superseded_word = |token: &str| {
        matches!(token, "old" | "older" | "previous" | "outdated")
    };
    let is_version_word = |token: &str| matches!(token, "version" | "versions" | "ver" | "vers");
    let superseded = tokens.first().is_some_and(|token| is_superseded_word(token));
    let versioned = tokens.get(1).is_some_and(|token| is_version_word(token));
    return superseded && versioned;
}

/// Flat option paths rendered as an indented tree: an option whose parent is
/// also an option sits one level in, so a nested choice (goal → quantity tier)
/// reads as a hierarchy instead of an undifferentiated list.
pub(crate) fn option_tree_lines(options: &[String]) -> Vec<String>
{
pub(crate)     use std::collections::BTreeSet;
    let known: BTreeSet<&str> = options.iter().map(String::as_str).collect();
    // Parents before children: a flat list can carry readme-derived options in
    // detection order, which would otherwise indent a child above its parent.
    let mut ordered: Vec<&str> = options.iter().map(String::as_str).collect();
    ordered.sort();
    let mut lines = Vec::new();
    for option in ordered
    {
        let depth = option
            .match_indices('/')
            .filter(|(index, _)| known.contains(&option[..*index]))
            .count();
        lines.push(format!("{}{}", "  ".repeat(depth), option));
    }
    return lines;
}

/// Format a Unix timestamp (seconds) as a readable UTC datetime. Returns an
/// em dash for a zero/unknown timestamp.
pub(crate) fn human_datetime(unix_secs: u64) -> String
{
    if unix_secs == 0
    {
        return "—".to_string();
    }
    let days = (unix_secs / SECONDS_PER_DAY) as i64;
    let seconds_of_day = unix_secs % SECONDS_PER_DAY;
    let date = civil_from_days(days);
    let year = date.year;
    let month = date.month;
    let day = date.day;
    let hour = seconds_of_day / SECONDS_PER_HOUR;
    let minute = (seconds_of_day % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let second = seconds_of_day % SECONDS_PER_MINUTE;
    return format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC");
}

/// Howard Hinnant's civil-from-days: days since 1970-01-01 to (year, month, day).
struct CivilDate
{
    year: i64,
    month: u32,
    day: u32,
}

fn civil_from_days(days: i64) -> CivilDate
{
    let z = days + CIVIL_EPOCH_OFFSET_DAYS;
    let era = if z >= 0 { z } else { z - DAYS_BEFORE_ERA } / DAYS_PER_ERA;
    let day_of_era = z - era * DAYS_PER_ERA; // [0, 146096]
    let year_of_era = (day_of_era - day_of_era / FOUR_YEAR_CORRECTION_DAYS
        + day_of_era / CENTURY_CORRECTION_DAYS
        - day_of_era / DAYS_BEFORE_ERA)
        / DAYS_PER_COMMON_YEAR; // [0, 399]
    let year = year_of_era + era * YEARS_PER_ERA;
    let day_of_year = day_of_era
        - (DAYS_PER_COMMON_YEAR * year_of_era + year_of_era / LEAP_YEAR_DIVISOR
            - year_of_era / YEARS_PER_CENTURY); // [0, 365]
    let month_position =
        (MONTH_FORMULA_MULTIPLIER * day_of_year + MONTH_FORMULA_OFFSET) / MONTH_FORMULA_DIVISOR; // [0, 11]
    let day = (day_of_year
        - (MONTH_FORMULA_DIVISOR * month_position + MONTH_FORMULA_OFFSET)
            / MONTH_FORMULA_MULTIPLIER
        + 1) as u32; // [1, 31]
    let month = if month_position < MARCH_BASED_MONTH_COUNT {
        month_position + JANUARY_FEBRUARY_SHIFT
    } else {
        month_position - MARCH_BASED_YEAR_END_SHIFT
    } as u32; // [1, 12]
    let year = if month <= FEBRUARY_MONTH {
        year + 1
    } else {
        year
    };
    return CivilDate { year, month, day };
}

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
pub(crate) fn human_bytes(bytes: u64) -> String
{
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= BYTE_UNIT_SCALE && unit < UNITS.len() - 1
    {
        value /= BYTE_UNIT_SCALE;
        unit += 1;
    }
    return if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    };
}
