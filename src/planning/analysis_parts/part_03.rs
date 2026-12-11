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

fn is_url_word(word: &str) -> bool
{
    let lower = word.to_ascii_lowercase();
    return lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.");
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
        .filter(|candidate| names_candidate_path(line, candidate))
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

/// Where the candidate's name appears in the normalized line, if it does.
/// A line that names a payload and a destination matches both; the payload
/// comes first in prose ("Put X to Y").
fn candidate_match_position(line: &str, candidate: &str) -> usize
{
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let words = name_words(file_name(&lower));
    return line.find(&words).unwrap_or(usize::MAX);
}

fn names_candidate_path(line: &str, candidate: &str) -> bool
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

struct SourceCandidateLine<'a>
{
    candidate: &'a str,
    line: &'a str,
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
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if names_sa_modloader(line, adapter)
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
    if names_install_folder(line, game_root_aliases)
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

const MIN_GAME_NAME_ALIAS_LENGTH: usize = 4;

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

fn names_install_folder(line: &str, aliases: &[String]) -> bool
{
    return has_game_root_mention(line) || has_game_name_root_mention(line, aliases);
}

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

fn has_gta3_img_mention(line: &str) -> bool
{
    return line.contains("gta3 img")
        || line.contains("gta3img")
        || line.contains("gta3 image")
        || line.contains("img archive")
        || line.contains("models/gta3")
        || line.contains("models gta3")
}

fn infer_source_from_target_and_contents(
    target: Option<&str>,
    report: &PackageReport,
) -> Option<String>
{
    let target = target?.to_ascii_lowercase();
    if target == "cleo_plugins" || target == "cleo_plugin" || target.ends_with("/cleo_plugins")
    {
        return source_with_extensions(report, &["cleo"])
            .or_else(|| source_named_like(report, &["cleo_plugins", "cleo_plugin"]));
    }
    if target == "cleo_text" || target.ends_with("/cleo_text")
    {
        return source_with_extensions(report, &["fxt"])
            .or_else(|| source_named_like(report, &["cleo_text"]));
    }
    if target == "cleo_modules" || target.ends_with("/cleo_modules")
    {
        return source_named_like(report, &["cleo_modules"]);
    }
    if target == "cleo_saves" || target.ends_with("/cleo_saves")
    {
        return source_named_like(report, &["cleo_saves"]);
    }
    if target == "cleo"
    {
        return source_with_extensions(report, &["cs", "cs4", "cs3", "fxt"])
            .or_else(|| source_named_like(report, &["cleo"]));
    }
    if target == "modloader"
    {
        return source_with_game_mirror(report)
            .or_else(|| source_with_extensions(report, &["dff", "txd"]))
            .or_else(|| source_named_like(report, &["modloader"]));
    }
    if target.ends_with("/gta3.img")
    {
        return source_with_extensions(report, &["dff", "txd"])
            .or_else(|| source_named_like(report, &["gta3.img", "models"]));
    }
    if matches!(
        target.as_str(),
        "data" | "models" | "text" | "anim" | "audio"
    )
    {
        return source_named_like(report, &[&target]);
    }
    if target == "."
    {
        return source_with_extensions(report, &["asi", "dll", "ini"]);
    }
    return None
}

fn source_with_extensions(report: &PackageReport, extensions: &[&str]) -> Option<String>
{
    let mut common: Option<Vec<String>> = None;
    let mut tops: BTreeSet<String> = BTreeSet::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let matched = extensions.iter().any(|extension| path.to_ascii_lowercase().ends_with(&format!(".{extension}")));
        if !matched
        {
            continue;
        }
        let parts: Vec<String> = path.split('/').map(str::to_string).collect();
        tops.insert(if parts.len() > 1 { parts[0].clone() } else { ".".to_string() });
        let parents = &parts[..parts.len().saturating_sub(1)];
        common = Some(match common {
            None => parents.to_vec(),
            Some(current) => current.iter().zip(parents).take_while(|(l, r)| l == r).map(|(l, _)| l.clone()).collect(),
        });
    }
    let common = common?;
    if common.is_empty()
    {
        return shortest_source(tops);
    }
    return Some(common.join("/"));
}

/// Whether the target path begins with the folder's name, so the folder is a
/// destination segment rather than the source.
fn target_names_folder(target: &str, folder: &str) -> bool
{
    let name = file_name(&normalize_path(folder).to_ascii_lowercase()).to_string();
    if name.is_empty()
    {
        return false;
    }
    let target = target.to_ascii_lowercase();
    return target == name || target.starts_with(&format!("{name}/"));
}

/// File names a raw readme line quotes (`move "d3d9.dll" …`). The normalized
/// line strips dots and quotes, so this must read the original text. Only
/// quoted names are used: an unquoted `gta_sa.exe` usually locates the game
/// folder rather than naming a file to copy.
pub(crate) fn quoted_file_names_in_text(text: &str) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    for (index, segment) in text
        .split(['"', '\u{201c}', '\u{201d}', '\''])
        .enumerate()
    {
        if index % MATCH_PAIR_INDEX == 0
        {
            continue;
        }
        let lower = segment.trim().to_ascii_lowercase();
        if lower.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((stem, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let plausible = stem.len() >= MATCH_MIN_STEM_CHARS
            && extension.len() >= MATCH_MIN_EXTENSION_CHARS
            && extension.len() <= MATCH_MAX_EXTENSION_CHARS
            && extension
                .chars()
                .all(|character| character.is_ascii_alphabetic());
        if plausible && !names.contains(&lower)
        {
            names.push(lower);
        }
    }
    return names;
}

/// The package source that actually contains one of the named files, so an
/// instruction about a downloaded file never borrows an unrelated folder.
fn source_containing_named_file(report: &PackageReport, names: &[String]) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        if entry.is_dir
        {
            continue;
        }
        let path = normalize_path(&entry.path);
        let name = file_name(&path).to_ascii_lowercase();
        if !names.contains(&name)
        {
            continue;
        }
        roots.insert(top_level_or_parent_source(&path));
    }
    return shortest_source(roots);
}

fn source_named_like(report: &PackageReport, names: &[&str]) -> Option<String>
{
    return package_source_candidates(report)
        .into_iter()
        .find(|candidate| {
            let name = file_name(&candidate.to_ascii_lowercase()).to_string();
            names.iter().any(|expected| &name == expected)
        })
}

fn package_source_candidates(report: &PackageReport) -> Vec<String>
{
    let mut candidates = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        for depth in 1..=parts.len().min(MAX_TARGET_PATH_DEPTH)
        {
            candidates.insert(parts[..depth].join("/"));
        }
    }
    return candidates.into_iter().collect()
}

fn source_with_game_mirror(report: &PackageReport) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.iter().any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "data" | "models" | "text" | "anim" | "audio"
            )
        })
        {
            roots.insert(top_level_or_parent_source(&path));
        }
    }
    return shortest_source(roots)
}

fn requirement_target_from_line(line: &str, raw: &str) -> Option<String>
{
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_modloader_mention(line)
    {
        return Some("Mod Loader".to_string());
    }
    if line.contains("asi loader") || line.contains("asiloader")
    {
        return Some("ASI Loader".to_string());
    }
    if line.contains("scripthook") || line.contains("script hook")
    {
        return Some("ScriptHook".to_string());
    }
    if line.contains("silentpatch") || line.contains("silent patch")
    {
        return Some("SilentPatch".to_string());
    }
    if line.contains("1 0 exe")
        || line.contains("original exe")
        || line.contains("hoodlum exe")
        || line.contains("us 1 0")
    {
        return Some("GTA SA 1.0 executable".to_string());
    }
    if let Some(target) = crate::planning::readme_prose::clean_game_requirement(line)
    {
        return Some(target);
    }
    return crate::planning::readme_prose::requirement_target_from_raw(raw);
}

/// A requirement marker inside a negated clause ("no additional mod … is
/// needed") states the opposite: nothing has to be installed.
fn has_negated_requirement(line: &str) -> bool
{
    const NEGATED_PHRASES: [&str; 15] = [
        "not needed",
        "no need",
        "don't need",
        "dont need",
        "do not need",
        "doesn't need",
        "does not need",
        "isn't needed",
        "is not needed",
        "aren't needed",
        "are not needed",
        "not required",
        "isn't required",
        "is not required",
        "without needing",
    ];
    if NEGATED_PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let Some(needed_at) = line.find("needed") else {
        return false;
    };
    let window_start = needed_at.saturating_sub(MATCH_WINDOW_BEFORE_CHARS);
    let window = &line[window_start..needed_at];
    let before_is_negated = window.contains(" no ")
        || window.ends_with("no ")
        || window.contains("without ");
    return before_is_negated || line.trim_start().starts_with("no ");
}

fn copy_instruction_score(input: CopyInstructionScoreInput<'_>) -> ConfidenceScore
{
    let mut confidence: f32 = COPY_SCORE_BASE;
    let mut reasons = Vec::new();
    if input.source.is_some()
    {
        confidence += COPY_SCORE_VERB_BONUS;
        reasons.push("source matched readme/package contents".to_string());
    }
    if input.target.is_some()
    {
        confidence += COPY_SCORE_TARGET_BONUS;
        reasons.push("target resolved to a game folder".to_string());
    }
    if input.install_verb
    {
        confidence += COPY_SCORE_SOURCE_BONUS;
        reasons.push("install/copy verb present".to_string());
    }
    if input.install_section
    {
        confidence += COPY_SCORE_CONTENT_BONUS;
        reasons.push("inside install/manual section".to_string());
    }
    if has_game_root_mention(input.line) || has_cleo_mention(input.line) || has_modloader_mention(input.line)
    {
        confidence += COPY_SCORE_CONTEXT_BONUS;
        reasons.push("target wording is explicit".to_string());
    }
    if input.line.contains("contents")
    {
        confidence -= COPY_SCORE_AMBIGUITY_PENALTY;
        reasons.push("source wording says contents; review destination shape".to_string());
    }
    if input.source.is_none()
    {
        reasons.push("source not found".to_string());
    }
    if input.target.is_none()
    {
        reasons.push("target not found".to_string());
    }
    return ConfidenceScore {
        value: confidence.clamp(0.0, COPY_SCORE_MAX),
        reasons,
    }
}

fn add_readme_instruction_hint(instruction: &ReadmeInstruction, hints: &mut BTreeSet<String>)
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    hints.insert(format!(
        "readme instruction {} {} -> {} confidence {:.0}% ({}, line {}){}",
        instruction.action,
        source,
        target,
        instruction.confidence * CONFIDENCE_PERCENT_SCALE,
        instruction.source_readme,
        instruction.line_number,
        crate::planning::readme_prose::review_reason_note(
            &instruction.confidence_reasons,
            if instruction.confidence >= crate::settings::readme_auto_confidence()
            {
                crate::planning::readme_prose::ReviewNote::AutoProposed
            }
            else
            {
                crate::planning::readme_prose::ReviewNote::NeedsReview
            },
        )
    ));
}

fn has_install_verb(line: &str) -> bool
{
    return [
        "copy",
        "copied",
        "copying",
        "put",
        "paste",
        "place",
        "placed",
        "move",
        "moved",
        "extract",
        "extracted",
        "unpack",
        "unpacked",
        "unzip",
        "unzipped",
        "drag",
        "drop",
        "transfer",
        "install",
        "copiar",
        "copie",
        "skopiuj",
        "skopiruyte",
        "instalar",
        "instalacja",
        "ustanovka",
    ]
    .iter()
    .any(|word| has_line_token(LineNeedle { line, needle: word }))
}

fn is_readme_section_heading(line: &str) -> bool
{
    return is_install_section_heading(line)
        || has_line_token(LineNeedle { line, needle: "optional" })
        || has_line_token(LineNeedle { line, needle: "requirements" })
        || has_line_token(LineNeedle { line, needle: "requirement" })
        || has_line_token(LineNeedle { line, needle: "compatibility" })
}

fn is_install_section_heading(line: &str) -> bool
{
    let words = line.split_whitespace().count();
    return words <= SHORT_LINE_WORD_LIMIT
        && (has_line_token(LineNeedle { line, needle: "install" })
            || has_line_token(LineNeedle { line, needle: "installation" })
            || has_line_token(LineNeedle { line, needle: "manual" }))
}

fn has_requirement(line: &str) -> bool
{
    return line.contains("requires")
        || line.contains("require ")
        || line.contains("requirement")
        || line.contains("dependencies")
        || line.contains("dependency")
        || line.contains("needed")
        || line.contains("need ")
        || line.contains("must have")
        || line.contains("you need")
}

fn has_optional_marker(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "optional" })
        || has_line_token(LineNeedle { line, needle: "bonus" })
        || line.contains("for rosa")
        || line.contains("compatibility patch")
        || line.contains("if you want")
}

/// Whether a compatibility paragraph declares named incompatibilities, so its
/// list items inherit the meaning ("These mods are NOT compatible with X:").
pub(crate) fn paragraph_declares_incompatibility(paragraph: &str) -> bool
{
    return paragraph.contains("not compatible") || paragraph.contains("incompatible");
}

/// The line of a compatibility paragraph that actually declares the
/// incompatibility. A list item inheriting that meaning must quote the author's
/// warning (`WARNING Incompatible with German version!`), not only its own label
/// (`* Nude Mod`), or the conflict reads as if the label were the accusation.
pub(crate) fn paragraph_incompatibility_clause(paragraph: &str) -> Option<String>
{
    for line in paragraph.lines()
    {
        let lower = line.to_ascii_lowercase();
        if lower.contains("not compatible") || lower.contains("incompatible")
        {
            return Some(line.trim().to_string());
        }
    }
    return None;
}

fn has_load_after_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority after", "load after", "loads after"]).is_some();
}

fn has_load_before_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority before", "load before", "loads before"]).is_some();
}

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

/// The name an ordering line actually gives ("Load after Proper Fixes.").
/// Generic continuations ("this", "the game") and missing names yield `None`,
/// so the instruction stays evidence-only.
fn order_target_from_line(line: &str, markers: &[&str]) -> Option<String>
{
    const SEPARATORS: [char; 10] = ['.', ',', ';', '!', '?', '(', ')', '[', ']', ':'];
    for marker in markers
    {
        let Some(index) = order_phrase_index(line, &[*marker]) else {
            continue;
        };
        let tail = line[index + marker.len()..].trim_start_matches([' ', ':', '-', '>']);
        let target = tail
            .split(SEPARATORS)
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches(['\'', '"']);
        if target.is_empty() || target.len() > MATCH_MAX_TARGET_CHARS
        {
            continue;
        }
        let lower = target.to_ascii_lowercase();
        let generic = [
            "this",
            "the game",
            "everything",
            "everything else",
            "all mods",
            "all other mods",
            "other mods",
            "mod loader",
            "cleo",
            "it",
            "them",
        ];
        if generic.contains(&lower.as_str())
        {
            continue;
        }
        return Some(target.to_string());
    }
    return None;
}

pub(crate) fn load_after_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority after", "load after", "loads after"]);
}

pub(crate) fn load_before_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority before", "load before", "loads before"]);
}

/// The ordering target an instruction names: the marker's own line first (so
/// an adjacent ordering sentence in the same paragraph cannot bleed into the
/// name), falling back to the paragraph for readmes that wrap the instruction.
pub(crate) fn load_after_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_after_target_from_line(line).or_else(|| load_after_target_from_line(evidence));
}

pub(crate) fn load_before_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_before_target_from_line(line).or_else(|| load_before_target_from_line(evidence));
}

fn has_skip_install_marker(line: &str) -> bool
{
    return line.contains("do not install")
        || line.contains("dont install")
        || line.contains("do not copy")
        || line.contains("dont copy")
        // Negated placement: "cannot be installed on ModLoader" states where a
        // file must NOT go and must never become a copy root.
        || line.contains("cant be installed")
        || line.contains("can't be installed")
        || line.contains("cannot be installed")
        || line.contains("should not be installed")
        || line.contains("nao pode ser instalado")
        || line.contains("não pode ser instalado")
}

/// Generic modding guidance ("how to install a CLEO mod", "CLEO mods can be
/// installed in either place") describes possibilities, not this package's
/// layout. Treating it as an instruction rewrites real plans, so it is not an
/// instruction at all.
fn has_generic_install_guidance(line: &str) -> bool
{
    return line.contains("how to install")
        || line.contains("install instructions")
        || line.contains("install option")
        || line.contains("installation option")
        // An archive editor's file-picker workflow is not a package copy.
        || line.contains("oiv file")
        || line.contains("package installer")
        || line.contains("reverse manual install")
        // "Extract X to your desktop" edits a game file outside the manager.
        || line.contains("your desktop")
        // An interactive installer's own menu prose is not a step list.
        || line.contains("select your mods")
        || line.contains("typing in the number")
        || line.contains("installation instructions")
        || line.contains("install guide")
        || line.contains("installation guide")
        || line.contains("como instalar")
        || line.contains("when installing a")
        || line.contains("ao instalar")
        || line.contains("can be installed in")
        || line.contains("pode ser instalado")
        || line.contains("prefer to include")
        || line.contains("prefira incluir")
        || line.contains("preferably install")
        // A loader's own description/usage prose teaches how to install *any*
        // mod, not how to install this package: "easy way to install and
        // uninstall your modifications", "the usage is simple", "to install a
        // mod in Mod Loader".
        || line.contains("install and uninstall")
        || line.contains("instalar e desinstalar")
        || line.contains("install a mod")
        || line.contains("instalar um mod")
        || line.contains("usage is simple")
        || line.contains("deseja instalar")
}

fn top_level_or_parent_source(path: &str) -> String
{
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() <= 1
    {
        return ".".to_string();
    }
    return parts[..parts.len().saturating_sub(1).min(1)].join("/");
}

fn shortest_source(roots: BTreeSet<String>) -> Option<String>
{
    return roots
        .into_iter()
        .min_by(|left, right| left.len().cmp(&right.len()).then_with(|| left.cmp(right)))
}

fn has_cleo_mention(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "cleo" })
        || line.contains("cleo folder")
        || line.contains("cleo directory")
        || line.contains("cleo dir")
}

fn has_modloader_mention(line: &str) -> bool
{
    return line.contains("modloader") || line.contains("mod loader") || line.contains("mod-loader");
}

/// Whether a line's "mod loader" can be San Andreas's ModLoader, the folder a
/// `modloader` target means. Other games have no ModLoader: in a GTA V readme
/// the words name Lenny's Mod Loader, and that game maps the target to its
/// root. An install the manager cannot identify is treated as San Andreas.
fn names_sa_modloader(line: &str, adapter: Option<GameAdapterId>) -> bool
{
    return has_modloader_mention(line)
        && adapter.is_none_or(GameAdapterId::has_sa_runtime_mechanics);
}

/// Target strategy for a folder the author places in the game folder: a direct
/// managed copy at the game root, not the bootstrap kind a literal "game root"
/// would select.
const README_PLACEMENT_TARGET_STRATEGY: &str = "game directory (readme placement)";

/// A high-confidence readme sentence that places a named package folder in the
/// game folder outranks the detector's loader mirror for that same folder: the
/// author has said where the folder goes. Only the mirror is replaced — a
/// component split that routes files somewhere specific keeps its routing, and
/// a sentence below the auto threshold changes nothing.
fn apply_readme_placement_instructions(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let placements: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction.target.as_deref() == Some("."))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if placements.is_empty()
    {
        return;
    }
    // Only a folder the detector mirrored into the loader needs correcting; a
    // folder already placed elsewhere agrees with the author.
    let mirrored_sources: BTreeSet<String> = report
        .install_candidates
        .iter()
        .filter(|candidate| candidate.target_strategy.contains("modloader"))
        .map(|candidate| normalize_path(&candidate.source_root).to_ascii_lowercase())
        .filter(|source| placements.contains(source))
        .collect();
    if mirrored_sources.is_empty()
    {
        return;
    }
    // The sentence places the whole folder, so its split candidates (one for
    // the ASI, one for a config, ...) collapse into one folder root. Otherwise
    // the split copies only the recognised files and leaves the rest behind.
    let mut merged: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut kept = Vec::new();
    for candidate in std::mem::take(&mut report.install_candidates)
    {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        if !mirrored_sources.contains(&source)
        {
            kept.push(candidate);
            continue;
        }
        let entry = merged.entry(source).or_insert_with(|| InstallCandidate {
            source_root: candidate.source_root.clone(),
            target_strategy: String::new(),
            file_count: 0,
            total_bytes: 0,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: Vec::new(),
        });
        entry.component_paths.extend(candidate.component_paths);
        entry.notes.extend(candidate.notes);
        entry.file_paths.extend(candidate.file_paths);
    }
    let mut placed = Vec::new();
    for (_, mut candidate) in merged
    {
        candidate.target_strategy = README_PLACEMENT_TARGET_STRATEGY.to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        let source_path = normalize_path(&candidate.source_root);
        candidate.file_paths = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| normalize_path(&entry.path))
            .filter(|path| {
                path_is_under_source(path, &source_path) && !is_runtime_payload_path(path)
            })
            .collect();
        candidate.file_count = candidate.file_paths.len();
        candidate.total_bytes = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| !is_runtime_payload_path(&normalize_path(&entry.path)))
            .filter(|entry| path_is_under_source(&normalize_path(&entry.path), &source_path))
            .map(|entry| entry.size)
            .sum();
        placed.push(candidate.source_root.clone());
        kept.push(candidate);
    }
    report.install_candidates = kept;
    placed.sort();
    report.context_hints.insert(format!(
        "readme places {} in the game folder; the loader mirror was dropped",
        placed.join(", ")
    ));
}

fn path_is_under_source(path: &str, source: &str) -> bool
{
    let path = path.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    return path == source || path.starts_with(&format!("{source}/"));
}

/// Loader proxies and game executables are runtime content a run never copies;
/// keeping them out of the merged candidate's file list also keeps the folder
/// root out of the bootstrap kind.
fn is_runtime_payload_path(path: &str) -> bool
{
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|known| *known == name)
        || crate::constants::game_executable_names()
            .iter()
            .any(|known| *known == name);
}

/// A translation container's immediate language folders are the choices. One
/// candidate for the whole container would copy
/// `cleo_text/<language>/file`, but CLEO reads text files flat, so split the
/// container into one candidate per language; each is an option and copies
/// its own files directly into the target.
fn split_translation_container_candidates(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let container_keys: Vec<String> = roots
        .iter()
        .filter(|(_, candidate)| {
            normalize_path(&candidate.source_root)
                .rsplit('/')
                .next()
                .is_some_and(is_translation_folder_name)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in container_keys
    {
        let Some(candidate) = roots.remove(&key) else {
            continue;
        };
        let container = normalize_path(&candidate.source_root);
        let children = translation_language_folders(entries, &container);
        if children.len() < MATCH_MIN_CHILDREN
        {
            roots.insert(key, candidate);
            continue;
        }
        // The language folders are the choices; the container itself no
        // longer names a source, so it does not belong in the option list.
        state
            .option_roots
            .retain(|option| !option.eq_ignore_ascii_case(&container));
        for child in children
        {
            let files = candidate
                .file_paths
                .iter()
                .filter(|path| path_is_under_source(&normalize_path(path), &child))
                .cloned()
                .collect::<Vec<_>>();
            if files.is_empty()
            {
                continue;
            }
            let (file_count, total_bytes) = entries
                .iter()
                .filter(|entry| !entry.is_dir)
                .filter(|entry| path_is_under_source(&normalize_path(&entry.path), &child))
                .fold((0usize, 0u64), |(count, bytes), entry| {
                    (count + 1, bytes + entry.size)
                });
            let mut notes = candidate.notes.clone();
            notes.insert(format!("language folder of {container}"));
            roots.insert(
                child.clone(),
                InstallCandidate {
                    source_root: child.clone(),
                    target_strategy: candidate.target_strategy.clone(),
                    file_count,
                    total_bytes,
                    component_paths: candidate.component_paths.clone(),
                    notes,
                    file_paths: files,
                },
            );
            state.option_roots.insert(child);
        }
    }
}

/// The immediate child folders of a translation container that hold files.
fn translation_language_folders(entries: &[PackageEntry], container: &str) -> BTreeSet<String>
{
    let container_parts: Vec<&str> = container.split('/').filter(|part| !part.is_empty()).collect();
    let mut folders = BTreeSet::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() <= container_parts.len()
        {
            continue;
        }
        let shares_container = parts
            .iter()
            .zip(&container_parts)
            .all(|(part, container)| part.eq_ignore_ascii_case(container));
        if !shares_container
        {
            continue;
        }
        folders.insert(parts[..container_parts.len() + 1].join("/"));
    }
    return folders;
}

/// When a package's readme names exactly one source folder with high
/// confidence, that folder is the author's install even if the shared-payload
/// heuristic grouped it with a sibling as an alternative (a base pack beside a
/// one-model alternate). A package whose readme names several sources may
/// genuinely describe choices, so its option groups are left alone.
fn apply_readme_author_sources(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let sources: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction_names_a_quoted_source(instruction))
        .filter(|instruction| !instruction_lists_alternatives(&instruction.text))
        .filter(|instruction| !instruction_mentions_optional_content(&instruction.text))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if sources.is_empty()
    {
        return;
    }
    // The author's named folder is the install; option groups that are the
    // folder itself or live inside it are alternatives of its contents, not of
    // the folder as a whole.
    report.option_groups.retain(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        return !sources.iter().any(|source| {
            return option == *source || option.starts_with(&(source.clone() + "/"));
        });
    });
}

/// A sentence offering optional content ("optional urbanizations", Portuguese
/// "opcionais", an "extras" folder) is a choice, not the package install; its
/// quoted source must not be taken out of the option list.
fn instruction_mentions_optional_content(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return [" optional", " opcional", " opcionais", " extras", " extra ", " bonus", " bônus", " choose", " escolha", " elige", " select one"]
        .iter()
        .any(|word| lowered.contains(word));
}

/// A sentence choosing between quoted alternatives ("Extract the "2K" or "4K"
/// folder") must keep the alternative grouping; an "and" list is cumulative
/// ("Extract the "CLEO" and "modloader" folders to your GTA SA folder").
fn instruction_lists_alternatives(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return lowered.contains(" or ") || lowered.contains(" ou ");
}

/// Whether the sentence explicitly quotes the folder it names. Prose that
/// describes choices ("options (Waxed or Pubic Hair)") can also resolve to one
/// source at high confidence; only an explicit, quoted folder instruction is
/// strong enough to override the alternative grouping.
fn instruction_names_a_quoted_source(instruction: &ReadmeInstruction) -> bool
{
    let Some(source) = instruction.source.as_deref() else {
        return false;
    };
    let name = file_name(&source.to_ascii_lowercase()).to_string();
    let wanted = name_words(&name);
    return quoted_spans_in_text(&instruction.text)
        .iter()
        .any(|quoted| name_words(&quoted.to_ascii_lowercase()) == wanted);
}

/// Within one install target, a candidate whose files overlap another's but
/// that ships fewer files is an overlay (an alternate texture beside the base
/// pack). Operations apply in candidate order, so an overlay must run after
/// the pack it overlays; otherwise the base overwrites the chosen overlay's
/// file.
fn order_overlay_candidates(candidates: &mut [InstallCandidate])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate()
    {
        for other in candidates.iter().skip(index + 1)
        {
            if candidate.target_strategy != other.target_strategy
            {
                continue;
            }
            if shared_relative_files(candidate, other) == 0
            {
                continue;
            }
            let smaller = match candidate.file_count.cmp(&other.file_count)
            {
                std::cmp::Ordering::Less => candidate,
                std::cmp::Ordering::Greater => other,
                std::cmp::Ordering::Equal => continue,
            };
            overlays.insert(smaller.source_root.to_ascii_lowercase());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    candidates.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root.to_ascii_lowercase());
        let right_overlay = overlays.contains(&right.source_root.to_ascii_lowercase());
        return left_overlay.cmp(&right_overlay);
    });
}

fn shared_relative_files(left: &InstallCandidate, right: &InstallCandidate) -> usize
{
    let left_files: BTreeSet<String> = left
        .file_paths
        .iter()
        .map(|path| relative_to_source(path, &left.source_root))
        .collect();
    return right
        .file_paths
        .iter()
        .filter(|path| {
            let relative = relative_to_source(path, &right.source_root);
            left_files.contains(&relative)
        })
        .count();
}

fn relative_to_source(path: &str, source: &str) -> String
{
    let path = normalize_path(path);
    let source = normalize_path(source);
    let relative = path
        .strip_prefix(&(source.clone() + "/"))
        .unwrap_or(&path);
    return relative.to_ascii_lowercase();
}

struct GameTreeMirror
{
    source: String,
    strategy: String,
    component: Option<Component>,
}

/// A path below a variant root that mirrors the game tree
/// ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"): the copy source is the
/// tree's own folder so `Urbanize/…` stays under CLEO. A tree folder at the
/// package root is not a mirror (index 0).
fn game_tree_mirror(path: &str) -> Option<GameTreeMirror>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate()
    {
        if index == 0
        {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        let (strategy, component, include_segment) = match lower.as_str()
        {
            "cleo" => ("cleo", Some(Component::Cleo), true),
            "modloader" => ("modloader", None, true),
            "data" | "models" | "text" | "anim" | "audio" => (".", None, false),
            _ => continue,
        };
        let source = if include_segment
        {
            parts[..=index].join("/")
        }
        else
        {
            parts[..index].join("/")
        };
        return Some(GameTreeMirror {
            source,
            strategy: strategy.to_string(),
            component,
        });
    }
    return None;
}
