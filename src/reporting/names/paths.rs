//! Path spellings: normalized and game-relative forms, containment and folder membership, drive prefixes, file names and stems.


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
/// The directory holding `path`. A bare file name (`out.img`) has an empty
/// parent path from `Path::parent`, which names no directory; the current
/// folder is the directory that holds it.
pub(crate) fn containing_directory(path: &std::path::Path) -> &std::path::Path
{
    let Some(parent) = path.parent() else
    {
        return std::path::Path::new(".");
    };
    if parent.as_os_str().is_empty()
    {
        return std::path::Path::new(".");
    }
    return parent;
}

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

/// A file name without its extension, for stem matching beside a plugin.
pub(crate) fn file_stem(lower_path: &str) -> String
{
    let name = lower_path.rsplit('/').next().unwrap_or(lower_path);
    return name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name).to_string();
}
