//! Infers which package folder or file a readme line names as its source.

use super::{file_name, has_line_path, LinePath, has_line_token, LineNeedle, has_line_phrase, name_words, compact_name, normalize_path, PackageReport, BTreeSet};

pub(in crate::planning::analysis) const MAX_TARGET_PATH_DEPTH: usize = 3;

pub(in crate::planning::analysis) const MIN_SOURCE_NAME_LEN: usize = 2;

/// Infer which package folder a readme line names. A line that spells out a
/// folder path may name any depth, so the longest matching path is the most
/// specific. A line that only names a folder ("extract the folder X") is
/// relative to the readme that says it: a readme in the package root means the
/// root folder, not a same-named folder inside an option variant. When several
/// same-named folders exist and none is beside the readme, the line is
/// ambiguous — no source is claimed rather than one being guessed.
pub(in crate::planning::analysis) fn infer_source_from_line(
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
        path_matches.sort_by(|left, right| {
            return right.len().cmp(&left.len()).then_with(|| left.cmp(right));
        });
        let longest = path_matches.first().map_or(0, |candidate| return candidate.len());
        let best: Vec<&&String> = path_matches
            .iter()
            .filter(|candidate| return candidate.len() == longest)
            .collect();
        let first = **best.first()?;
        if best.iter().any(|candidate| return **candidate != first)
        {
            return None;
        }
        return Some(first.clone());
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
    if let [only] = beside_readme.as_slice()
    {
        return Some((*only).clone());
    }
    if let [only] = best.as_slice()
    {
        return Some((*only).clone());
    }
    return None;
}

pub(in crate::planning::analysis) fn is_source_candidate_match_for_line(context: SourceCandidateLine<'_>) -> bool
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

pub(in crate::planning::analysis) fn has_candidate_path_name(line: &str, candidate: &str) -> bool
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
pub(in crate::planning::analysis) fn candidate_match_position(line: &str, candidate: &str) -> usize
{
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let words = name_words(file_name(&lower));
    return line.find(&words).unwrap_or(usize::MAX);
}

pub(in crate::planning::analysis) fn source_parent(candidate: &str) -> &str
{
    return candidate.rsplit_once('/').map(|(parent, _)| parent).unwrap_or("");
}

/// The folder a readme sits in, as a package-relative path (empty at the root).
pub(in crate::planning::analysis) fn readme_folder(path: &str) -> String
{
    let normalized = normalize_path(path);
    return normalized
        .rsplit_once('/')
        .map(|(folder, _)| folder.to_string())
        .unwrap_or_default();
}

pub(in crate::planning::analysis) struct SourceCandidateLine<'a>
{
    pub(in crate::planning::analysis) candidate: &'a str,
    pub(in crate::planning::analysis) line: &'a str,
}

pub(in crate::planning::analysis) fn infer_source_from_target_and_contents(
    target: Option<&str>,
    report: &PackageReport,
    hints: &[crate::capabilities::package_store::SourceHintSpec],
) -> Option<String>
{
    let target = target?.to_ascii_lowercase();
    for hint in hints
    {
        if !source_hint_matches_target(&hint.target, &target)
        {
            continue;
        }
        if !hint.mirror_folders.is_empty()
            && let Some(source) = source_with_game_mirror(report, &hint.mirror_folders)
        {
            return Some(source);
        }
        if !hint.extensions.is_empty()
            && let Some(source) = source_with_extensions(report, &hint.extensions)
        {
            return Some(source);
        }
        if !hint.names.is_empty()
            && let Some(source) = source_named_like(report, &hint.names)
        {
            return Some(source);
        }
    }
    return None;
}

fn source_hint_matches_target(hint: &str, target: &str) -> bool
{
    return target == hint || target.ends_with(&format!("/{hint}"));
}

pub(in crate::planning::analysis) fn source_with_extensions(report: &PackageReport, extensions: &[String]) -> Option<String>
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
        let Some((_, parents)) = parts.split_last() else {
            continue;
        };
        tops.insert(parents.first().map_or_else(|| ".".to_string(), String::clone));
        common = Some(match common {
            None => parents.to_vec(),
            Some(current) => current.iter().zip(parents).take_while(|(left, right)| left == right).map(|(left, _)| left.clone()).collect(),
        });
    }
    let common = common?;
    if common.is_empty()
    {
        return shortest_source(tops);
    }
    return Some(common.join("/"));
}

pub(in crate::planning::analysis) fn source_named_like(report: &PackageReport, names: &[String]) -> Option<String>
{
    let mut matches: Vec<String> = package_source_candidates(report)
        .into_iter()
        .filter(|candidate| {
            let name = file_name(&candidate.to_ascii_lowercase()).to_string();
            return names.iter().any(|expected| return &name == expected);
        })
        .collect();
    let depth = |candidate: &str| return candidate.split('/').count();
    matches.sort_by(|left, right| {
        return depth(left).cmp(&depth(right)).then_with(|| left.cmp(right));
    });
    let first = matches.first()?;
    let shallowest = depth(first);
    if matches
        .iter()
        .any(|candidate| return candidate != first && depth(candidate) == shallowest)
    {
        return None;
    }
    return Some(first.clone());
}

pub(in crate::planning::analysis) fn package_source_candidates(report: &PackageReport) -> Vec<String>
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
            let Some(prefix) = parts.get(..depth) else {
                break;
            };
            candidates.insert(prefix.join("/"));
        }
    }
    return candidates.into_iter().collect()
}

pub(in crate::planning::analysis) fn source_with_game_mirror(
    report: &PackageReport,
    mirror_folders: &[String],
) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.iter().any(|part| {
            mirror_folders
                .iter()
                .any(|folder| folder.eq_ignore_ascii_case(part))
        })
        {
            roots.insert(top_level_or_parent_source(&path));
        }
    }
    return shortest_source(roots)
}

/// Whether the target path begins with the folder's name, so the folder is a
/// destination segment rather than the source.
pub(in crate::planning::analysis) fn is_target_naming_folder(target: &str, folder: &str) -> bool
{
    let name = file_name(&normalize_path(folder).to_ascii_lowercase()).to_string();
    if name.is_empty()
    {
        return false;
    }
    let target = target.to_ascii_lowercase();
    return target == name || target.starts_with(&format!("{name}/"));
}

/// The package source that actually contains one of the named files, so an
/// instruction about a downloaded file never borrows an unrelated folder.
pub(in crate::planning::analysis) fn source_containing_named_file(report: &PackageReport, names: &[String]) -> Option<String>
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

pub(in crate::planning::analysis) fn top_level_or_parent_source(path: &str) -> String
{
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let [top, _, ..] = parts.as_slice() else {
        return ".".to_string();
    };
    return (*top).to_string();
}

pub(in crate::planning::analysis) fn shortest_source(roots: BTreeSet<String>) -> Option<String>
{
    let mut roots: Vec<String> = roots.into_iter().collect();
    roots.sort_by(|left, right| {
        return left.len().cmp(&right.len()).then_with(|| left.cmp(right));
    });
    let first = roots.first()?;
    let length = first.len();
    if roots.iter().any(|root| return root != first && root.len() == length)
    {
        return None;
    }
    return Some(first.clone());
}
