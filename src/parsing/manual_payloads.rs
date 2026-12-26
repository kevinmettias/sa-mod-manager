use crate::prelude::*;

mod unrecognized;
mod documentation_paths;
mod recovered;
mod option_groups;

pub(crate) use self::unrecognized::synthesize_unrecognized_payloads;
pub(crate) use self::documentation_paths::is_documentation_path;
pub(crate) use self::recovered::recovered_manual_payloads;
use self::option_groups::option_group_for;

/// The names among `entries` the game's save strategy calls saves. This only
/// describes a package: a strategy that cannot say is logged once, and an
/// install of the package is refused with the same reason.
fn recognised_save_names(context: &crate::game::GameContext, entries: &[PackageEntry]) -> BTreeSet<String>
{
    let names: BTreeSet<String> = entries
        .iter()
        .filter(|entry| return !entry.is_dir)
        .filter_map(|entry| return normalize_path(&entry.path).rsplit('/').next().map(str::to_string))
        .collect();
    let mut saves = BTreeSet::new();
    for name in names
    {
        match context.is_save_file_name(&name)
        {
            Ok(true) =>
            {
                saves.insert(name);
            }
            Ok(false) =>
            {}
            Err(error) =>
            {
                log_warn!("which files of the package are saves is not known: {error}");
                break;
            }
        }
    }
    return saves;
}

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
    let saves = recognised_save_names(&context, entries);
    let mut payloads: Vec<ManualPayload> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let name = path.rsplit('/').next().unwrap_or(&path);
        let user_data = saves.contains(name)
            || (!saves.is_empty() && context.is_declared_user_data_name(name));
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
        let (tool, reason) = match context.manual_payload_rule(&extension)
        {
            Some((tool, reason)) =>
            {
                let reason = context
                    .add_on_pack_registration_reason(&path)
                    .unwrap_or_else(|| reason.to_string());
                (tool.to_string(), reason)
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

#[cfg(test)]
mod tests;
