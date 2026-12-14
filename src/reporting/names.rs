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

/// Name key shared by sibling variant folders. `None` when the folder
/// carries no variant marker, so ordinary folders are never a choice.
pub(crate) fn variant_family_key(folder: &str) -> Option<String>
{
    let lower = folder.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty()
    {
        return None;
    }
    let is_resolution = |token: &str| {
        let digits = token.strip_suffix('p').unwrap_or("");
        (!digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
            || matches!(token, "2k" | "4k" | "8k" | "hd" | "sd")
    };
    if tokens.iter().any(|token| is_resolution(token))
    {
        let remaining: Vec<&str> = tokens
            .iter()
            .copied()
            .filter(|token| !is_resolution(token))
            .collect();
        let generic = remaining
            .iter()
            .all(|token| matches!(*token, "version" | "res" | "resolution" | "quality" | "texture" | "textures" | "pack" | "mode"));
        return Some(if remaining.is_empty() {
            "resolution".to_string()
        } else if generic {
            // "HD Version" beside "Low res version" is one quality choice, not
            // two unrelated families.
            "kind:quality".to_string()
        } else {
            remaining.join(" ")
        });
    }
    // Distribution modes are one choice per package: additive vs replacement
    // content, and single-player vs multiplayer-server content. Siblings are
    // grouped whatever the folder spelling (`[Add-On]`, `Replace`, `FiveM`,
    // `SP - OIV`, `Multiplayer`).
    let is_install_mode = tokens.windows(PAIR_WINDOW).any(|pair| {
        pair == ["add", "on"]
            || pair == ["five", "m"]
            || pair == ["single", "player"]
            || pair == ["multi", "player"]
    }) || tokens.iter().any(|token| {
        matches!(
            *token,
            "addon"
                | "replace"
                | "replacement"
                | "fivem"
                | "sp"
                | "mp"
                | "singleplayer"
                | "multiplayer"
                | "samp" | "mta"
                // Loader delivery for DirectX hooking mods (ENB, ReShade,
                // dgVoodoo): a wrapper DLL and an injector are one choice.
                | "wrapper"
                | "injector"
                // Delivery method stated as a folder: a loose manual install
                // beside the tool's own installer (OIV, package installer).
                | "manual"
                | "install"
                | "installer"
        )
    });
    if is_install_mode
    {
        return Some("kind:install-mode".to_string());
    }
    // Architecture folders: install the build for the game's bitness, not both.
    let is_architecture = tokens.iter().any(|token| {
        matches!(*token, "x64" | "x86" | "x32" | "win64" | "win32" | "amd64")
    }) || tokens
        .windows(PAIR_WINDOW)
        .any(|pair| pair == ["64", "bit"] || pair == ["32", "bit"]);
    if is_architecture
    {
        return Some("kind:architecture".to_string());
    }
    // Quality tiers ship the same content at different settings ("1 - High",
    // "2 - Medium", "Low", "Ultra"); install one, not all.
    if tokens
        .iter()
        .any(|token| matches!(*token, "high" | "medium" | "low" | "ultra" | "quality"))
    {
        return Some("kind:quality".to_string());
    }
    // Degree and quantity levels: "For Less Mods" / "For More Mods",
    // "Default Trash Density" / "More Trash Density", "0,5x traffic" /
    // "5x traffic". Siblings each name one setting level; installing all of
    // them would overwrite one complete choice with another.
    if tokens.iter().any(|token| {
        matches!(
            *token,
            "less"
                | "more"
                | "fewer"
                | "default"
                | "standard"
                | "stock"
                | "vanilla"
                | "custom"
                | "remove"
                | "none"
                | "disabled"
                | "enabled"
        ) || is_multiplier_token(token)
    })
    {
        return Some("kind:level".to_string());
    }
    for marker in ["version", "edition", "variant", "preset", "alternative"]
    {
        if tokens
            .iter()
            .any(|token| *token == marker || token.ends_with(marker))
        {
            return Some(format!("kind:{marker}"));
        }
    }
    return None;
}

/// A quantity multiplier folder token: `2x`, `0,5x`, `1.5x` (the tokenizer
/// splits punctuation, so the numeric part is what remains before the `x`).
fn is_multiplier_token(token: &str) -> bool
{
    let Some(digits) = token.strip_suffix('x') else {
        return false;
    };
    return !digits.is_empty()
        && digits.chars().all(|character| character.is_ascii_digit());
}

/// The variant-family folder a candidate belongs to, when one of its ancestors
/// is a marked choice (`1 - High`, `Minimal Edition`, …). Shared-file
/// alternative detection then groups whole choices instead of every file
/// candidate inside them, which otherwise turns one tier folder into dozens of
/// per-file option roots.
pub(crate) fn option_family_root(source: &str) -> String
{
    let parts: Vec<&str> = source.split('/').filter(|part| !part.is_empty()).collect();
    for index in (0..parts.len()).rev()
    {
        if variant_family_key(parts[index]).is_some()
        {
            return parts[..=index].join("/");
        }
    }
    return source.to_string();
}

/// A name reduced to lowercase alphanumeric words, for comparing a readme's
/// prose to a package folder or file name ("Wheel Detach" == "wheeldetach"
/// only when compacted separately; this keeps the words spaced).
pub(crate) fn name_words(name: &str) -> String
{
    return name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
}

/// A file name without its extension, for stem matching beside a plugin.
pub(crate) fn file_stem(lower_path: &str) -> String
{
    let name = lower_path.rsplit('/').next().unwrap_or(lower_path);
    return name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name).to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the report lines under judgment are what these name.
    const THIRD_LINE_INDEX: usize = 2;
    const FOURTH_LINE_INDEX: usize = 3;
    const ONE_DAY_UNIX: u64 = SECONDS_PER_DAY;
    const BILLION_SECONDS_UNIX: u64 = 1_000_000_000;
    const RECENT_SAMPLE_UNIX: u64 = 1_700_000_000;

    #[test]
    fn human_datetime_formats_known_timestamps()
    {
        assert_eq!(human_datetime(0), "—");
        assert_eq!(human_datetime(ONE_DAY_UNIX), "1970-01-02 00:00:00 UTC");
        assert_eq!(
            human_datetime(BILLION_SECONDS_UNIX),
            "2001-09-09 01:46:40 UTC"
        );
        assert_eq!(
            human_datetime(RECENT_SAMPLE_UNIX),
            "2023-11-14 22:13:20 UTC"
        );
    }

    #[test]
    fn resolution_and_quality_spellings_share_one_choice_family()
    {
        let hd = variant_family_key("HD Version");
        assert_eq!(hd, variant_family_key("Low res version(For weak PC's)"));
        assert_ne!(
            variant_family_key("HD Map"),
            variant_family_key("HD Weapons"),
            "distinct payload families stay apart"
        );
    }




    #[test]
    fn readme_names_are_text_documents_only()
    {
        for name in readme_names_are_text_documents_only_cases()
        {
            assert!(is_readme_name(name), "{name} is a readme");
        }
        for name in readme_names_are_text_documents_only_cases_2()
        {
            assert!(!is_readme_name(name), "{name} is payload, not a readme");
        }
    }




    /// Cases for `readme_names_are_text_documents_only`, declared apart from the logic that reads them.
    fn readme_names_are_text_documents_only_cases() -> Vec<&'static str>
    {
        return vec!["readme.txt", "Installation Read Me.rtf", "Read Me.txt", "install_notes.md", "README", "changelog.nfo", "readme.html", "Incompatible Mods.txt", "Incompatibilities.txt", "ENB Files (READ or nothing will work!).txt",];
    }

    /// Cases for `readme_names_are_text_documents_only`, declared apart from the logic that reads them.
    fn readme_names_are_text_documents_only_cases_2() -> Vec<&'static str>
    {
        return vec!["Install.oiv", "Uninstaller.oiv", "installer.exe", "Install.dll", "install_package.7z", "spread_sheet.txt", "reader_notes.txt",];
    }


    #[test]
    fn instructions_and_readmes_in_other_languages_are_readmes()
    {
        // `Instructions.txt` is as common an English readme name as any, and
        // modders write theirs in their own language (`Инструкция.txt`,
        // `Liesmich.txt`, `Léeme.txt`). None was read as a readme: its install
        // lines were ignored, and a handling row in it was not flagged, though
        // ModLoader scans a mod folder's .txt files and applies such rows.
        for name in instructions_and_readmes_in_other_languages_are_readmes_cases()
        {
            assert!(is_readme_name(name), "{name} is a readme");
        }
    }

    /// Cases for `instructions_and_readmes_in_other_languages_are_readmes`, declared apart from the logic that reads them.
    fn instructions_and_readmes_in_other_languages_are_readmes_cases() -> Vec<&'static str>
    {
        return vec![
            "Instructions.txt", "INSTRUCTION.txt", "Инструкция.txt", "Установка.txt", "Прочти меня.txt", "ЧИТАТЬ!.txt",
            "Liesmich.txt", "Léeme.txt", "Instrucciones.txt", "Lisez-moi.txt", "Leggimi.txt", "Przeczytaj.txt",
            "Instrukcja.txt", "Instruções.txt", "Beni Oku.txt",
        ];
    }

    #[test]
    fn legal_documents_are_not_readmes()
    {
        for name in legal_documents_are_not_readmes_cases()
        {
            assert!(is_legal_document_name(name), "{name} is legal text");
            assert!(!is_readme_name(name), "{name} must not be read as a readme");
        }
        for name in legal_documents_are_not_readmes_cases_2()
        {
            assert!(!is_legal_document_name(name), "{name} is not legal text");
        }
    }



    /// Cases for `legal_documents_are_not_readmes`, declared apart from the logic that reads them.
    fn legal_documents_are_not_readmes_cases() -> Vec<&'static str>
    {
        return vec!["license.txt", "LICENCE.rtf", "COPYING.txt", "GPLv3.txt", "lgpl-2.1.md", "EULA.txt", "Copyright Notice.txt",];
    }

    /// Cases for `legal_documents_are_not_readmes`, declared apart from the logic that reads them.
    fn legal_documents_are_not_readmes_cases_2() -> Vec<&'static str>
    {
        return vec!["README.txt", "informations.txt", "Install notes.txt"];
    }
    #[test]
    fn uninstall_paths_are_recognized_by_whole_tokens()
    {
        assert!(is_uninstall_path("Uninstall.oiv"));
        assert!(is_uninstall_path("Traffic/Uninstall/popcycle.dat"));
        assert!(is_uninstall_path("Tools\\Uninstaller\\readme.txt"));
        assert!(!is_uninstall_path("UninstallableContent/hud.dat"));
        assert!(!is_uninstall_path("Traffic/popcycle.dat"));
    }

    #[test]
    fn option_paths_render_as_an_indented_tree()
    {
        let options = vec![
            "optionals/Optional presets/motion blur".to_string(),
            "optionals/ENB presets".to_string(),
            "Standalone".to_string(),
            "optionals".to_string(),
        ];
        let lines = option_tree_lines(&options);
        // Sorted so a parent always precedes its children.
        assert_eq!(lines[0], "Standalone");
        assert_eq!(lines[1], "optionals");
        assert_eq!(lines[THIRD_LINE_INDEX], "  optionals/ENB presets");
        // Only ancestors that are themselves options add indentation.
        assert_eq!(lines[FOURTH_LINE_INDEX], "  optionals/Optional presets/motion blur");
    }

    #[test]
    fn superseded_versions_and_backups_are_reference_material()
    {
        assert!(is_reference_folder_name("Old Versions"));
        assert!(is_reference_folder_name("Old ver. 1.9.3"));
        assert!(is_reference_folder_name("Previous Versions"));
        assert!(is_reference_folder_name("Backup"));
        assert!(is_reference_folder_name("Backups"));
        assert!(!is_reference_folder_name("Versions"));
        assert!(!is_reference_folder_name("Old School Cars"));
        assert!(!is_reference_folder_name("Legacy"));
        assert!(is_documentation_folder_name("advanced_plugin_management_example"));
        assert!(!is_documentation_folder_name("ExampleMod"));
        assert!(!is_documentation_folder_name("Old Versions"));
    }
}
