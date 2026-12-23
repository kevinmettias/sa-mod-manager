// check-test-coverage: allow-untested The tests in mod_remove/tests.rs exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

mod library_retention;
mod disk_usage;
mod bootstrap_guard;
mod keyed_records;

pub(crate) use self::library_retention::LibraryRetention;
use self::disk_usage::directory_size;
use self::bootstrap_guard::{recorded_bootstrap_files, bootstrap_still_installed};
use self::keyed_records::forget_mod_records;

/// What removing an imported mod would delete or edit.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ModRemoval
{
    pub(crate) id: String,
    pub(crate) config_dir: Option<PathBuf>,
    pub(crate) library_dir: Option<PathBuf>,
    pub(crate) local_package_dir: Option<PathBuf>,
    pub(crate) profiles: Vec<String>,
    /// Profiles that do not parse, so removal cannot tell whether they list
    /// the mod: reported, since one repaired later may still name it.
    pub(crate) unreadable_profiles: Vec<String>,
    pub(crate) bytes: u64,
    pub(crate) trash_batches: Vec<PathBuf>,
    /// The game-folder files a `bootstrap-install` of the mod put in place,
    /// when one is recorded: removal waits for `bootstrap-uninstall`.
    pub(crate) bootstrap_files: Option<Vec<String>>,
}

pub(crate) fn plan_mod_removal(game_root: &Path, mod_id: &str) -> Result<ModRemoval, AppError>
{
    let id = safe_name(mod_id);
    let state = state_directory(game_root);
    let config_dir = state.join("mods").join(&id);
    let library_dir = state.join("library").join(&id);
    let local_package_dir = state.join("local-packages").join(&id);
    let mut removal = ModRemoval {
        id: id.clone(),
        config_dir: config_dir.is_dir().then_some(config_dir.clone()),
        library_dir: library_dir.is_dir().then_some(library_dir.clone()),
        local_package_dir: local_package_dir.is_dir().then_some(local_package_dir.clone()),
        profiles: Vec::new(),
        unreadable_profiles: Vec::new(),
        bytes: 0,
        trash_batches: Vec::new(),
        bootstrap_files: recorded_bootstrap_files(game_root, &id),
    };
    if let Some(path) = &removal.config_dir
    {
        removal.bytes = removal.bytes.saturating_add(directory_size(path));
    }
    if let Some(path) = &removal.library_dir
    {
        removal.bytes = removal.bytes.saturating_add(directory_size(path));
    }
    if let Some(path) = &removal.local_package_dir
    {
        removal.bytes = removal.bytes.saturating_add(directory_size(path));
    }

    let profiles_dir = state.join("profiles");
    if let Ok(entries) = fs::read_dir(&profiles_dir)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if !path.is_file() || path.extension().and_then(OsStr::to_str) != Some("json")
            {
                continue;
            }
            let Ok(profile) = read_profile_json(&path) else {
                let name = path.file_stem().and_then(OsStr::to_str).unwrap_or_default();
                removal.unreadable_profiles.push(name.to_string());
                continue;
            };
            let referenced = profile.mods.iter().any(|member| {
                member.id == id
                    || member
                        .config
                        .parent()
                        .and_then(Path::file_name)
                        .and_then(OsStr::to_str)
                        == Some(id.as_str())
            });
            if referenced
            {
                removal.profiles.push(profile.name);
            }
        }
    }

    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if removal.config_dir.is_none()
        && removal.library_dir.is_none()
        && removal.local_package_dir.is_none()
        && removal.profiles.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no imported mod `{id}` found under {}",
            state.display()
        )));
    }
    return Ok(removal);
}

/// Remove the mod's library/config folders and drop it from every profile.
/// `keep_library` leaves the extracted source in place (re-import is cheap).
pub(crate) fn remove_mod(
    game_root: &Path,
    mod_id: &str,
    keep_library: LibraryRetention,
) -> Result<ModRemoval, AppError>
{
    let keep_library = keep_library.is_keeping();
    let mut removal = plan_mod_removal(game_root, mod_id)?;
    // The runtime files a bootstrap install put in the game folder outlive
    // the mod's record otherwise: still loaded, and no longer listed.
    if let Some(files) = &removal.bootstrap_files
    {
        return Err(bootstrap_still_installed(&removal.id, files));
    }
    validate_mod_removal(game_root, &removal, keep_library)?;
    let state = state_directory(game_root);
    let profiles_dir = state.join("profiles");
    let profile_paths: Vec<PathBuf> = removal
        .profiles
        .iter()
        .map(|name| profiles_dir.join(format!("{name}.json")))
        .collect();
    // Keep the pre-removal profile files recoverable before rewriting them.
    if let Some(batch) = crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        &profile_paths,
    )?
    {
        removal.trash_batches.push(batch);
    }
    for profile_name in removal.profiles.clone()
    {
        let path = profiles_dir.join(format!("{profile_name}.json"));
        let mut profile = read_profile_json(&path)?;
        let is_removed = |member: &ProfileModEntry| {
            return member.id == removal.id
                || member
                    .config
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(OsStr::to_str)
                    == Some(removal.id.as_str());
        };
        let removed_slots = super::separators::shown_slots(&profile.mods, is_removed);
        profile.mods.retain(|member| !is_removed(member));
        let forgot = super::membership::try_forget_profile_mod_references(&mut profile, &removal.id);
        if !removed_slots.is_empty() || forgot
        {
            write_profile_json_file(&path, game_root, &profile)?;
        }
        if !removed_slots.is_empty()
        {
            super::separators::shift_separators_after_removal(&state, &profile_name, &removed_slots)?;
        }
    }
    forget_mod_records(game_root, &mut removal)?;
    // The cached update result is keyed by the id too; it is only a cache, so
    // nothing is kept: the next mod under this id gets its own check.
    super::update_check::forget_update_cache(game_root, &removal.id);
    if let Some(path) = &removal.config_dir
        && let Some(batch) =
            crate::workspace::trash::move_paths_to_trash(game_root, "mod-config", std::slice::from_ref(path))?
    {
        removal.trash_batches.push(batch);
    }
    if !keep_library
        && let Some(path) = &removal.library_dir
        && let Some(batch) =
            crate::workspace::trash::move_paths_to_trash(game_root, "mod-library", std::slice::from_ref(path))?
    {
        removal.trash_batches.push(batch);
    }
    if let Some(path) = &removal.local_package_dir
        && let Some(batch) = crate::workspace::trash::move_paths_to_trash(
            game_root,
            "local-packages",
            std::slice::from_ref(path),
        )?
    {
        removal.trash_batches.push(batch);
    }
    if keep_library
    {
        removal.library_dir = None;
    }
    return Ok(removal);
}

/// Let package-declared executable plugins validate a mod removal before any
/// profile or folder is touched.
fn validate_mod_removal(
    game_root: &Path,
    removal: &ModRemoval,
    keep_library: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_mod_removal_with_plugins(&spec.plugins, game_root, removal, keep_library);
}

fn validate_mod_removal_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    removal: &ModRemoval,
    keep_library: bool,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateModRemoval))
    {
        return Ok(());
    }
    let removal_value = serde_json::to_value(removal)
        .map_err(|err| AppError::Tool(format!("serialize mod removal: {err}")))?;
    let payload = serde_json::json!({
        "removal": removal_value,
        "keep_library": keep_library,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateModRemoval)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateModRemoval.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid removal verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the mod removal: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

#[cfg(test)]
mod tests;
