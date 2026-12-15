//! Orders overlay candidates after the packs they overlay within one install target.

use super::{InstallCandidate, BTreeSet, normalize_path};

/// Within one install target, a candidate whose files overlap another's but
/// that ships fewer files is an overlay (an alternate texture beside the base
/// pack). Operations apply in candidate order, so an overlay must run after
/// the pack it overlays; otherwise the base overwrites the chosen overlay's
/// file.
pub(in crate::planning::analysis) fn order_overlay_candidates(candidates: &mut [InstallCandidate])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate()
    {
        for other in candidates.iter().skip(index.saturating_add(1))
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

pub(in crate::planning::analysis) fn shared_relative_files(left: &InstallCandidate, right: &InstallCandidate) -> usize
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

pub(in crate::planning::analysis) fn relative_to_source(path: &str, source: &str) -> String
{
    let path = normalize_path(path);
    let source = normalize_path(source);
    let relative = path
        .strip_prefix(&(source.clone() + "/"))
        .unwrap_or(&path);
    return relative.to_ascii_lowercase();
}
