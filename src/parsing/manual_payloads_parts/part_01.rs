use crate::prelude::*;

/// Files that no install candidate claims but that need an external tool.
/// Without this, an archive-only package (loose `.img`, `.rpf`, `.wtd`, ...)
/// imports with zero operations and its payload silently disappears.
pub(crate) fn collect_manual_payloads(
    game_root: &Path,
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
) -> Vec<ManualPayload>
{
    let install = discover_install_at(game_root);
    let adapter = install
        .as_ref()
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    // The game's own executables are runtime, never mod content. A package that
    // ships one would otherwise lose it silently (flagged as a risk only).
    let game_executables: BTreeSet<String> = install
        .as_ref()
        .map(|install| {
            install
                .variants
                .iter()
                .flat_map(|variant| variant.executables.iter())
                .map(|name| name.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let covered: BTreeSet<String> = candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .map(|path| normalize_path(path).to_ascii_lowercase())
        .collect();
    let has_save = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| normalize_path(&entry.path).rsplit('/').next().map(str::to_string))
        .any(|name| adapter.is_save_file_name(&name));
    let mut payloads: Vec<ManualPayload> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let name = path.rsplit('/').next().unwrap_or(&path);
        let user_data = adapter.is_save_file_name(name)
            || (has_save && adapter.is_user_data_file_name(name));
        if user_data
        {
            payloads.push(ManualPayload {
                path,
                tool: "game saves".to_string(),
                reason: "player save/profile data belongs in the user's save folder; back it up or restore it there, do not install it into the game root"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        if is_documentation_path(&path)
        {
            continue;
        }
        // An uninstall folder or uninstaller package holds the game's original
        // files; applying it after installing would undo the mod. Report it as
        // a removal step instead of install content.
        if is_uninstall_path(&path)
        {
            payloads.push(ManualPayload {
                path,
                tool: "uninstall".to_string(),
                reason: "restores the game's original files; keep it for removing the mod, do not apply it after installing"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        if covered.contains(&path.to_ascii_lowercase())
        {
            continue;
        }
        if game_executables.contains(&name.to_ascii_lowercase())
        {
            payloads.push(ManualPayload {
                path,
                tool: "game executable".to_string(),
                reason: "replaces the game executable itself; keep a backup and install it deliberately, or remove it from the package - a run never copies it"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        let Some((_, extension)) = path.rsplit_once('.') else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let Some((tool, reason)) = adapter.manual_payload_rule(&extension) else {
            continue;
        };
        let reason = adapter
            .add_on_pack_registration_reason(&path)
            .unwrap_or_else(|| reason.to_string());
        payloads.push(ManualPayload {
            path,
            tool: tool.to_string(),
            reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    payloads.dedup_by(|left, right| left.path.eq_ignore_ascii_case(&right.path));
    return payloads;
}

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

/// Whether a package path is documentation rather than installable payload:
/// a documentation file name, any folder segment named as an example, sample,
/// template or docs folder, or a superseded/backup tree — unless an ancestor
/// explicitly offers it as a choice (`Optionals/…/Older versions` is content).
pub(crate) fn is_documentation_path(path: &str) -> bool
{
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some(name) = parts.last() else {
        return false;
    };
    if is_non_installable_name(name)
    {
        return true;
    }
    let ancestors = &parts[..parts.len().saturating_sub(1)];
    if ancestors
        .iter()
        .any(|folder| is_documentation_folder_name(folder))
    {
        return true;
    }
    if ancestors.iter().any(|folder| is_optional_folder_name(folder))
    {
        return false;
    }
    return is_reference_folder_name(name)
        || ancestors
            .iter()
            .any(|folder| is_reference_folder_name(folder));
}

fn is_non_installable_name(name: &str) -> bool
{
    return is_documentation_name(name)
        || is_system_metadata_name(name)
        || is_package_artifact_name(name);
}

fn is_documentation_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    if matches!(lower.as_str(), "docs" | "documentation" | "licenses" | "license")
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "pdf" | "doc" | "docx" | "rtf" | "jpg"
            | "jpeg" | "nfo"
    );
}

/// Screenshots, debug symbols, build projects and helper scripts are artifacts
/// of the package, not game content; they have no install destination and no
/// manual placement value.
fn is_package_artifact_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let Some((_, extension)) = lower.rsplit_once('.') else
    {
        return false;
    };
    return matches!(
        extension,
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "pdb"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "hxx"
            | "sln"
            | "vcxproj"
            | "vcproj"
            | "def"
            | "bat"
            | "cmd"
            | "ps1"
            | "sh"
    );
}

/// An ancestor that explicitly offers its contents as a choice: an `Optionals`
/// folder, a conditional add-on sentence, or a folder whose name says options.
fn is_optional_folder_name(folder: &str) -> bool
{
    let lower = folder.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}

/// Package files that neither a plan operation nor a manual payload covers.
/// A readme instruction that refines a coarse package root can leave the rest
/// of that root out of the plan; those files must stay visible as manual
/// steps instead of vanishing.
pub(crate) fn recovered_manual_payloads(
    report: &PackageReport,
    payloads: &[ManualPayload],
    plan: &InstallPlan,
) -> Vec<ManualPayload>
{
    let adapter = discover_install_at(&report.game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    let mut covered: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| normalize_path(&operation.source_root).to_ascii_lowercase())
        .collect();
    covered.extend(
        payloads
            .iter()
            .map(|payload| normalize_path(&payload.path).to_ascii_lowercase()),
    );
    let mut recovered = Vec::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        if is_path_accounted(&covered, &lower) || is_documentation_path(&path)
        {
            continue;
        }
        if is_uninstall_path(&path)
        {
            continue;
        }
        if option_group_for(&path, &report.option_groups).is_some()
        {
            continue;
        }
        let rule = manual_rule_for(&adapter, &lower);
        recovered.push(ManualPayload {
            path,
            tool: rule.tool,
            reason: rule.reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    return recovered;
}

fn is_path_accounted(sources: &[String], path: &str) -> bool
{
    return sources
        .iter()
        .any(|source| is_source_path_accounted(source, path));
}

fn is_source_path_accounted(source: &str, path: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    if source == path
    {
        return true;
    }
    return path.starts_with(&format!("{source}/"));
}

fn manual_rule_for(adapter: &GameAdapterId, path_lower: &str) -> ManualRule
{
    if let Some((_, extension)) = path_lower.rsplit_once('.')
    {
        if let Some((tool, reason)) = adapter.manual_payload_rule(extension)
        {
            return ManualRule { tool: tool.to_string(), reason: reason.to_string() };
        }
    }
    return ManualRule {
        tool: "manual placement".to_string(),
        reason: "the plan does not install this file; follow the mod's instructions or place it manually"
            .to_string(),
    };
}

struct ManualRule
{
    tool: String,
    reason: String,
}

/// The longest detected option folder containing this path, if any.
fn option_group_for(path: &str, option_groups: &[String]) -> Option<String>
{
    let lower = path.to_ascii_lowercase();
    return option_groups
        .iter()
        .map(|option| normalize_path(option))
        .filter(|option| {
            let option = option.to_ascii_lowercase();
            !option.is_empty()
                && (lower == option || lower.starts_with(&(option.clone() + "/")))
        })
        .max_by_key(|option| option.len());
}
