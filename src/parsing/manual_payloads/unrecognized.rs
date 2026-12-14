//! Package files no install rule recognises, named as `manual placement` steps so no payload is silently absent.

use super::{PackageEntry, InstallCandidate, ManualPayload, BTreeSet, normalize_path, is_documentation_path, option_group_for};

/// GTA V add-on content ships as `<folder>/dlc.rpf`; installing it means
/// copying the folder into the dlcpacks tree (or inserting the archive) and
/// registering the folder in `dlclist.xml`, which lives inside an archive the
/// manager cannot patch. The rule is structural — any package with this layout
/// gets the same guidance — not tied to a particular mod.
/// Files and folders no install candidate claims become `manual placement`
/// entries, so a payload is never silently absent. With no plan at all the
/// top-level paths are named once; when a plan exists, an uncovered top-level
/// is still named as a whole, and files inside a partially covered top-level
/// are named individually.
pub(crate) fn synthesize_unrecognized_payloads(
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
    manual_payloads: &[ManualPayload],
    option_groups: &[String],
) -> Vec<ManualPayload>
{
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut covered_tops: BTreeSet<String> = BTreeSet::new();
    let planned = candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .chain(manual_payloads.iter().map(|payload| &payload.path));
    for path in planned
    {
        let path = normalize_path(path).to_ascii_lowercase();
        if let Some(top) = path.split('/').next()
        {
            covered_tops.insert(top.to_string());
        }
        covered.insert(path);
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut payloads = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if covered.contains(&path.to_ascii_lowercase())
        {
            continue;
        }
        let top = path.split('/').next().unwrap_or(&path).to_string();
        // Documentation is never payload: a documentation file, or anything
        // under an example/template/docs folder.
        if top.is_empty() || is_documentation_path(&path)
        {
            continue;
        }
        // Inside a detected option (a quality tier, a variant folder), the
        // choice itself is the manual step; naming every file in it produces
        // hundreds of identical entries. Otherwise: name the exact file inside
        // a partially planned top-level, or the top-level as a whole.
        let option = option_group_for(&path, option_groups);
        let inside_plan = covered_tops.contains(&top.to_ascii_lowercase());
        let key = if let Some(option) = option
        {
            option
        }
        else if inside_plan
        {
            path.clone()
        }
        else
        {
            top.clone()
        };
        if !seen.insert(key.to_ascii_lowercase())
        {
            continue;
        }
        let folder = key != path;
        payloads.push(ManualPayload {
            path: key,
            tool: "manual placement".to_string(),
            reason: if folder
            {
                "no install rule recognises this path; follow the mod's instructions or place it manually"
                    .to_string()
            }
            else
            {
                "no install rule recognises this file; follow the mod's instructions or place it manually"
                    .to_string()
            },
            readme_evidence: None,
            choice_group: None,
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    return payloads;
}
