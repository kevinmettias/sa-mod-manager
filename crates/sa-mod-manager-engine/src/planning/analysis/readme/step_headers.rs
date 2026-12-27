//! The game folder or archive a step header navigates to or opens, and the game-relative target an absolute readme path names.

use super::{archive_destination_token, file_name, Path, normalize_path, is_drive_segment};

/// The folder a step header navigated to, used by a line that says only
/// "drag & drop … into the folder". A line naming an archive is an archive
/// step and does not borrow this folder destination.
pub(in crate::planning::analysis) fn step_folder_target(line: &str, step_folder: Option<&str>) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    if lower.contains("into the archive")
    {
        return None;
    }
    let points_at_folder = lower.contains("into the folder")
        || lower.contains("into that folder")
        || lower.contains("into this folder");
    if !points_at_folder
    {
        return None;
    }
    return step_folder.map(str::to_string);
}

/// The game-relative folder a step header navigates to ("Navigate to
/// \common\data", "Navigate to x:\Grand Theft Auto IV\common\data"), so a
/// following line that says only "into the folder" keeps its destination. The
/// header must spell out a path; "navigate to the folder" is prose, not one.
pub(in crate::planning::analysis) fn navigated_folder_destination(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let phrases = ["navigate to ", "go to ", "open the folder "];
    let (index, phrase) = phrases
        .iter()
        .find_map(|phrase| lower.find(phrase).map(|index| (index, *phrase)))?;
    let tail_start = index.checked_add(phrase.len())?;
    let tail = crate::game_strategies::trim_path_tail(line.get(tail_start..)?);
    if !tail.contains('\\') && !tail.contains('/')
    {
        return None;
    }
    let slashed = tail.replace('\\', "/");
    let relative = crate::game_strategies::tighten_path_segments(&slashed);
    let relative = strip_leading_drive(&relative);
    if relative.is_empty()
    {
        return None;
    }
    return Some(relative);
}

/// The archive a step header opens: "Open resident.rpf located in \pc\audio\Sfx"
/// becomes `pc/audio/Sfx/resident.rpf`. The header must say where the archive
/// lives, or spell out the path itself.
pub(in crate::planning::analysis) fn opened_archive_destination(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    if !lower.contains("open")
    {
        return None;
    }
    let token = archive_destination_token(line)?;
    let slashed_token = token.replace('\\', "/");
    let archive_name = file_name(&slashed_token).to_string();
    let phrases = ["located in ", "located at ", "found in "];
    let located = phrases
        .iter()
        .find_map(|phrase| lower.find(phrase).map(|index| (index, *phrase)));
    let Some((index, phrase)) = located else
    {
        if !slashed_token.contains('/')
        {
            return None;
        }
        let relative = crate::game_strategies::tighten_path_segments(&slashed_token);
        return Some(strip_leading_drive(&relative));
    };
    let tail_start = index.checked_add(phrase.len())?;
    let tail = crate::game_strategies::trim_path_tail(line.get(tail_start..)?);
    if !tail.contains('\\') && !tail.contains('/')
    {
        return None;
    }
    let folder_tail = tail.replace('\\', "/");
    let folder = crate::game_strategies::tighten_path_segments(&folder_tail);
    let folder = strip_leading_drive(&folder);
    if folder.is_empty()
    {
        return None;
    }
    return Some(format!("{folder}/{archive_name}"));
}

/// The game-relative target for an absolute readme path; a path naming the
/// game root itself is `"."`, not an empty string.
pub(in crate::planning::analysis) fn relative_game_target(game_root: &Path, path: &Path) -> Option<String>
{
    let relative = path.strip_prefix(game_root).ok()?;
    let normalized = normalize_path(&relative.display().to_string());
    return Some(if normalized.is_empty() { ".".to_string() } else { normalized });
}

pub(in crate::planning::analysis) fn strip_leading_drive(path: &str) -> String
{
    let mut parts = path.split('/');
    let Some(first) = parts.next() else
    {
        return path.to_string();
    };
    if is_drive_segment(first)
    {
        return parts.collect::<Vec<_>>().join("/");
    }
    return path.to_string();
}
