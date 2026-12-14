/// Matching heuristics shared by the analysis parts.
const MATCH_PAIR_INDEX: usize = 2;
const MATCH_MIN_STEM_CHARS: usize = 2;
const MATCH_MIN_EXTENSION_CHARS: usize = 2;
const MATCH_MAX_EXTENSION_CHARS: usize = 5;
const MATCH_WINDOW_BEFORE_CHARS: usize = 80;
const MATCH_MAX_TARGET_CHARS: usize = 60;
const MATCH_MIN_CHILDREN: usize = 2;
fn normalize_readme_line(line: &str) -> String
{
    // A URL is a link, never an install path: its words ("modloader",
    // "dlcpacks") must not be read as a destination. Strip whole URL tokens
    // before word matching; the raw line stays as the instruction evidence.
    let text = line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
    return text.replace('\\', "/")
        .replace(
            [
                '"', '\'', '`', '\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}',
            ],
            "",
        )
        .replace(['*', '\u{2022}', '\u{25e6}', '\u{25aa}', '\u{25ab}'], " ")
        .replace(['-', '\u{2013}', '\u{2014}', '\u{2192}', '\u{21d2}'], " ")
        .replace(
            [
                ':', ';', ',', '.', '(', ')', '[', ']', '{', '}', '<', '>', '_',
            ],
            " ",
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// The line with link tokens removed but its punctuation intact: a literal
/// path keeps its file extension (`anim.img`), while a URL can still never
/// masquerade as a destination.
fn strip_url_words(line: &str) -> String
{
    return line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
}

/// The folder a step header navigated to, used by a line that says only
/// "drag & drop … into the folder". A line naming an archive is an archive
/// step and does not borrow this folder destination.
fn step_folder_target(line: &str, step_folder: Option<&str>) -> Option<String>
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
fn navigated_folder_destination(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let phrases = ["navigate to ", "go to ", "open the folder "];
    let (index, phrase) = phrases
        .iter()
        .find_map(|phrase| lower.find(phrase).map(|index| (index, *phrase)))?;
    let tail = crate::game_strategies::trim_path_tail(&line[index + phrase.len()..]);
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
fn opened_archive_destination(line: &str) -> Option<String>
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
    let tail = crate::game_strategies::trim_path_tail(&line[index + phrase.len()..]);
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
fn relative_game_target(game_root: &Path, path: &Path) -> Option<String>
{
    let relative = path.strip_prefix(game_root).ok()?;
    let normalized = normalize_path(&relative.display().to_string());
    return Some(if normalized.is_empty() { ".".to_string() } else { normalized });
}

/// Infer which package folder a readme line names. A line that spells out a
/// folder path may name any depth, so the longest matching path is the most
/// specific. A line that only names a folder ("extract the folder X") is
/// relative to the readme that says it: a readme in the package root means the
/// root folder, not a same-named folder inside an option variant. When several
/// same-named folders exist and none is beside the readme, the line is
/// ambiguous — no source is claimed rather than one being guessed.
fn infer_source_from_line(
    line: &str,
    candidates: &[String],
    document_folder: &str,
) -> Option<String>
{
    let matches = candidates
        .iter()
        .filter(|candidate| is_source_candidate_match_for_line(SourceCandidateLine { candidate, line }))
        .collect::<Vec<_>>();
    let mut path_matches = matches
        .iter()
        .copied()
        .filter(|candidate| has_candidate_path_name(line, candidate))
        .collect::<Vec<_>>();
    if !path_matches.is_empty()
    {
        path_matches.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        return path_matches.first().map(|candidate| (*candidate).clone());
    }
    // Among bare names, the folder the sentence names first is the source:
    // "Put GTA VEHICLE SOUNDS to modloader" names the payload before the
    // destination, and `to modloader/` may itself be a wrapper folder. Equal
    // positions are the namesake case the readme folder disambiguates.
    let earliest = matches
        .iter()
        .map(|candidate| candidate_match_position(line, candidate))
        .min()
        .unwrap_or(0);
    let best = matches
        .iter()
        .copied()
        .filter(|candidate| candidate_match_position(line, candidate) == earliest)
        .collect::<Vec<_>>();
    let beside_readme = best
        .iter()
        .copied()
        .filter(|candidate| source_parent(candidate) == document_folder)
        .collect::<Vec<_>>();
    if beside_readme.len() == 1
    {
        return Some(beside_readme[0].clone());
    }
    if best.len() == 1
    {
        return Some(best[0].clone());
    }
    return None;
}

fn is_source_candidate_match_for_line(context: SourceCandidateLine<'_>) -> bool
{
    let candidate = context.candidate;
    let line = context.line;
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let name = file_name(&lower);
    if name.len() < MIN_SOURCE_NAME_LEN
    {
        return false;
    }
    return has_line_path(LinePath { line, path: &lower })
        || has_line_token(LineNeedle { line, needle: name })
        || line.contains(&format!("folder {name}"))
        || line.contains(&format!("directory {name}"))
        || line.contains(&format!("contents of {name}"))
        || line.contains(&format!("files from {name}"))
        // Readmes quote folder names: `Extract the folder "Proper Fixes" …`.
        // The quote makes the name one token to the token matcher, so accept
        // the delimited form as well.
        || line.contains(&format!("\"{name}\""))
        || line.contains(&format!("'{name}'"))
        || has_line_phrase(line, &name_words(name))
        // "WheelDetach" matches "Wheel Detach": compare compact forms.
        || line.split(|character: char| !character.is_alphanumeric()).any(|token| token.eq_ignore_ascii_case(&compact_name(name)))
}

fn has_candidate_path_name(line: &str, candidate: &str) -> bool
{
    // A single folder name is the same text as a one-segment path; only a
    // multi-segment candidate can be the path a line spells out.
    if !candidate.contains('/') && !candidate.contains('\\')
    {
        return false;
    }
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    return has_line_path(LinePath { line, path: &lower });
}

/// Where the candidate's name appears in the normalized line, if it does.
/// A line that names a payload and a destination matches both; the payload
/// comes first in prose ("Put X to Y").
fn candidate_match_position(line: &str, candidate: &str) -> usize
{
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let words = name_words(file_name(&lower));
    return line.find(&words).unwrap_or(usize::MAX);
}

fn source_parent(candidate: &str) -> &str
{
    return candidate.rsplit_once('/').map(|(parent, _)| parent).unwrap_or("");
}

/// The folder a readme sits in, as a package-relative path (empty at the root).
fn readme_folder(path: &str) -> String
{
    let normalized = normalize_path(path);
    return normalized
        .rsplit_once('/')
        .map(|(folder, _)| folder.to_string())
        .unwrap_or_default();
}

fn infer_target_from_line(
    line: &str,
    source: Option<&str>,
    game_root_aliases: &[String],
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    if has_gta3_img_mention(line)
    {
        // The mod's own ModLoader folder is decided by the plan, not here.
        return Some(crate::planning::PACKAGE_GTA3_IMG_TARGET.to_string());
    }
    if let Some(subfolder) = cleo_subfolder_mention(line)
    {
        return Some(subfolder.to_string());
    }
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_sa_modloader_name(line, adapter)
    {
        return Some("modloader".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "data" })
    {
        return Some("data".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "models" })
    {
        return Some("models".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "text" })
    {
        return Some("text".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "anim" })
    {
        return Some("anim".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "audio" })
    {
        return Some("audio".to_string());
    }
    if has_scripts_folder_mention(line)
    {
        return Some("scripts".to_string());
    }
    if has_plugins_folder_mention(line)
    {
        return Some("plugins".to_string());
    }
    if has_install_folder_name(line, game_root_aliases)
    {
        if let Some(source) = source
        {
            let source_name = file_name(&source.to_ascii_lowercase()).to_string();
            if matches!(
                source_name.as_str(),
                "cleo" | "data" | "models" | "text" | "anim" | "audio" | "modloader"
            )
            {
                return Some(source_name);
            }
        }
        return Some(".".to_string());
    }
    return None
}

fn has_gta3_img_mention(line: &str) -> bool
{
    return line.contains("gta3 img")
        || line.contains("gta3img")
        || line.contains("gta3 image")
        || line.contains("img archive")
        || line.contains("models/gta3")
        || line.contains("models gta3")
}

struct SourceCandidateLine<'a>
{
    candidate: &'a str,
    line: &'a str,
}

fn has_install_folder_name(line: &str, aliases: &[String]) -> bool
{
    return has_game_root_mention(line) || has_game_name_root_mention(line, aliases);
}

const MIN_GAME_NAME_ALIAS_LENGTH: usize = 4;

/// "in your GTA San Andreas" names the install folder. The game name must not
/// be followed by a path separator: "GTA San Andreas\modloader" names a
/// subfolder, not the root.
fn has_game_name_root_mention(line: &str, aliases: &[String]) -> bool
{
    for alias in aliases
    {
        let Some(position) = line.find(alias.as_str()) else {
            continue;
        };
        let rest = line[position + alias.len()..].trim_start();
        let follows_path = matches!(rest.chars().next(), Some('/') | Some('\\'));
        if follows_path
        {
            continue;
        }
        return true;
    }
    return false;
}

/// The adapter's own root vocabulary plus the detected display name, so both
/// "GTA 5 directory" and "Grand Theft Auto V folder" name the install root.
fn install_root_aliases(install: Option<&GameInstall>) -> Vec<String>
{
    let mut aliases: Vec<String> = install
        .map(|install| {
            install
                .adapter
                .root_aliases()
                .iter()
                .map(|alias| alias.to_string())
                .collect()
        })
        .unwrap_or_default();
    if let Some(install) = install
    {
        for alias in game_name_aliases(&install.display_name)
        {
            if !aliases.contains(&alias)
            {
                aliases.push(alias);
            }
        }
    }
    return aliases;
}

/// Folder aliases a readme can use for the game's install folder: the detected
/// game name and each alternative in a combined display name ("GTA IV /
/// EFLC"). Short aliases are refused so a stray word is not read as the root.
fn game_name_aliases(display_name: &str) -> Vec<String>
{
    let mut aliases = Vec::new();
    for part in display_name.split('/')
    {
        let alias = part.trim().to_ascii_lowercase();
        if alias.len() < MIN_GAME_NAME_ALIAS_LENGTH
        {
            continue;
        }
        if !aliases.contains(&alias)
        {
            aliases.push(alias);
        }
    }
    return aliases;
}

fn is_url_word(word: &str) -> bool
{
    let lower = word.to_ascii_lowercase();
    return lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.");
}

fn strip_leading_drive(path: &str) -> String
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
