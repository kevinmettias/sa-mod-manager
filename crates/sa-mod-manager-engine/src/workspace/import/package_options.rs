//! The parts of a package that can be chosen: which there are, which are taken, and
//! which of them stand for each other.

use super::{InstallCandidate, PackageReport};
use crate::planning::ModFile;
use crate::prelude::normalize_path;
use std::collections::BTreeSet;

/// A part of a package that can be left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageOption
{
    /// The folder or the file in the package, which is also the name to choose it by.
    pub source: String,
    pub files: usize,
    pub is_taken: bool,
    /// The parts that bring some of the same files, so that only one of them counts.
    pub alternatives: Vec<String>,
}

/// The parts that can be chosen. One is taken when a file of it gets into the game.
pub(super) fn options_of(report: &PackageReport, files: &[ModFile]) -> Vec<PackageOption>
{
    let mut sources: Vec<String> = Vec::new();
    for source in report.option_groups.iter().chain(&report.conditional_sources)
    {
        let source = normalize_path(source);
        if source.is_empty() || source == "."
        {
            continue;
        }
        for part in parts_of(&source, files, &report.install_candidates)
        {
            if !sources.iter().any(|known| return known.eq_ignore_ascii_case(&part))
            {
                sources.push(part);
            }
        }
    }
    let mut parts: Vec<Part<'_>> = Vec::new();
    // The outer folders come first, so that what lies in one finds it.
    sources.sort_by_key(|source| return source.matches('/').count());
    for source in sources
    {
        let of_it: Vec<&ModFile> = files.iter().filter(|file| return rest_in(&file.path, &source).is_some()).collect();
        if of_it.is_empty()
        {
            continue;
        }
        let names: BTreeSet<String> = of_it.iter().filter_map(|file| return rest_in(&file.path, &source)).collect();
        // A folder that has all files of the part around it is that part once more.
        match parts.iter_mut().find(|part| return rest_in(&source, &part.source).is_some() && part.files.len() == of_it.len())
        {
            Some(same) => same.names.extend(names),
            None => parts.push(Part { source, files: of_it, names }),
        }
    }
    parts.sort_by(|one, other| return one.source.cmp(&other.source));
    return parts
        .iter()
        .map(|part| {
            let others = parts.iter().filter(|other| {
                let is_apart = rest_in(&part.source, &other.source).is_none() && rest_in(&other.source, &part.source).is_none();
                return is_apart && !part.names.is_disjoint(&other.names);
            });
            return PackageOption {
                source: part.source.clone(),
                files: part.files.len(),
                is_taken: part.files.iter().any(|file| return file.target.is_some()),
                alternatives: others.map(|other| return other.source.clone()).collect(),
            };
        })
        .collect();
}

/// A part with its files, and with the ways to them from its folder.
struct Part<'a>
{
    source: String,
    files: Vec<&'a ModFile>,
    names: BTreeSet<String>,
}

/// The way from `folder` to `file` in small letters, or nothing when it is not in
/// there. That of the folder itself is empty.
fn rest_in(file: &str, folder: &str) -> Option<String>
{
    let [file, folder] = [file, folder].map(str::to_lowercase);
    let rest = file.strip_prefix(&folder)?;
    return if rest.is_empty() { Some(String::new()) } else { rest.strip_prefix('/').map(str::to_string) };
}

/// A folder such as `Optional` that only holds folders, each with a mod of its own,
/// is as many parts. One whose folders are those of the game is a single part.
fn parts_of(source: &str, files: &[ModFile], candidates: &[InstallCandidate]) -> Vec<String>
{
    let whole = vec![source.to_string()];
    let mut children: Vec<String> = Vec::new();
    for file in files
    {
        // The letters of the package are kept: the part is chosen by this name.
        let Some(rest) = rest_in(&file.path, source).filter(|rest| return !rest.is_empty()).and_then(|_| return file.path.get(source.len().saturating_add(1)..)) else
        {
            continue;
        };
        let Some((child, _)) = rest.split_once('/') else
        {
            return whole;
        };
        let child = format!("{source}/{child}");
        if !children.iter().any(|known| return known.eq_ignore_ascii_case(&child))
        {
            children.push(child);
        }
    }
    let holds_a_mod = |child: &String| {
        let is_in_it = |candidate: &&InstallCandidate| return rest_in(&normalize_path(&candidate.source_root), child).is_some_and(|rest| return !rest.is_empty());
        return candidates.iter().any(|candidate| return is_in_it(&candidate));
    };
    return if children.len() > 1 && children.iter().all(holds_a_mod) { children } else { whole };
}
