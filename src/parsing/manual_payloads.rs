use crate::prelude::*;

mod unrecognized;
mod documentation_paths;
mod recovered;
mod option_groups;

pub(crate) use self::unrecognized::synthesize_unrecognized_payloads;
pub(crate) use self::documentation_paths::is_documentation_path;
pub(crate) use self::recovered::recovered_manual_payloads;
use self::option_groups::option_group_for;

/// Files that no install candidate claims but that need an external tool.
/// Without this, an archive-only package (loose `.img`, `.rpf`, `.wtd`, ...)
/// imports with zero operations and its payload silently disappears.
pub(crate) fn collect_manual_payloads(
    game_root: &Path,
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
) -> Vec<ManualPayload>
{
    let context = crate::game::GameContext::resolve(game_root);
    return collect_manual_payloads_for_context(&context, entries, candidates);
}

/// As `collect_manual_payloads`, with the game context resolved once by the
/// caller.
pub(crate) fn collect_manual_payloads_for_context(
    context: &crate::game::GameContext,
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
) -> Vec<ManualPayload>
{
    let install = context.install.as_ref();
    let adapter = context.adapter();
    let compatibility_declared = context.compatibility().is_some();
    // The game's own executables are runtime, never mod content. A package that
    // ships one would otherwise lose it silently (flagged as a risk only).
    let game_executables: BTreeSet<String> = match install
    {
        Some(install) =>
        {
            install
                .variants
                .iter()
                .flat_map(|variant| variant.executables.iter())
                .map(|name| name.to_ascii_lowercase())
                .collect()
        }
        None =>
        {
            let mut names: BTreeSet<String> = context
                .package_executables()
                .into_iter()
                .map(|name| name.to_ascii_lowercase())
                .collect();
            if let Some(external) = context.external_install()
            {
                for variant in &external.variants
                {
                    names.extend(
                        variant
                            .executables
                            .iter()
                            .map(|name| name.to_ascii_lowercase()),
                    );
                }
            }
            if names.is_empty()
            {
                names = crate::constants::all_game_executable_names()
                    .into_iter()
                    .collect();
            }
            names
        }
    };
    let covered: BTreeSet<String> = candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .map(|path| normalize_path(path).to_ascii_lowercase())
        .collect();
    let has_save = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| normalize_path(&entry.path).rsplit('/').next().map(str::to_string))
        .any(|name| context.is_save_file_name(adapter, &name));
    let mut payloads: Vec<ManualPayload> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let name = path.rsplit('/').next().unwrap_or(&path);
        let user_data = context.is_save_file_name(adapter, name)
            || (has_save && context.is_user_data_file_name(adapter, name));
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
        let (tool, reason) = match context.manual_payload_rule(adapter, &extension)
        {
            Some((tool, reason)) =>
            {
                let reason = context
                    .add_on_pack_registration_reason(adapter, &path)
                    .unwrap_or_else(|| reason.to_string());
                (tool.to_string(), reason)
            }
            None if adapter.is_none() && !compatibility_declared =>
            {
                let Some((tool, reason)) = neutral_manual_rule(&extension) else
                {
                    continue;
                };
                (tool.to_string(), reason.to_string())
            }
            None => continue,
        };
        payloads.push(ManualPayload {
            path,
            tool,
            reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    payloads.dedup_by(|left, right| left.path.eq_ignore_ascii_case(&right.path));
    return payloads;
}

/// Tool rules that apply whatever the game is, for a root whose game does not
/// resolve to a compiled adapter.
pub(super) fn neutral_manual_rule(extension: &str) -> Option<(&'static str, &'static str)>
{
    return match extension
    {
        "oiv" => Some((
            "OpenIV",
            "OpenIV package (.oiv); apply it in OpenIV, not as loose files",
        )),
        "img" | "rpf" => Some((
            "OpenIV",
            "game archive content must be inserted with OpenIV; the manager does not edit archives",
        )),
        "vpp_pc" => Some((
            "the game's own packfile tools",
            "packfiles are replaced with the game's own tools",
        )),
        "vcdiff" | "xdelta" => Some((
            "xdelta3-compatible patcher",
            "binary patch must be applied by the game's patcher, not copied",
        )),
        _ => None,
    };
}

#[cfg(test)]
mod tests;
