// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Each remaining entry keeps a 100-priority step; fixtures use position two.
#[cfg(test)]
const LOAD_ORDER_STEP: usize = 100;
#[cfg(test)]
const SAMPLE_POSITION: usize = 2;

/// What removing an imported mod would delete or edit.
#[derive(Clone, Debug, Default)]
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
        removal.bytes += directory_size(path);
    }
    if let Some(path) = &removal.library_dir
    {
        removal.bytes += directory_size(path);
    }
    if let Some(path) = &removal.local_package_dir
    {
        removal.bytes += directory_size(path);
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

/// The destinations a recorded `bootstrap-install` of the mod wrote, or
/// `None` when it has none. A record that does not read still counts: its
/// files can be in the game folder all the same.
fn recorded_bootstrap_files(game_root: &Path, id: &str) -> Option<Vec<String>>
{
    let record = state_directory(game_root)
        .join("bootstrap-installs")
        .join(format!("{id}.json"));
    if !record.is_file()
    {
        return None;
    }
    let files = super::collect_bootstrap_installs(game_root)
        .into_iter()
        .find(|install| install.mod_id == id)
        .map_or_else(Vec::new, |install| install.files.into_iter().map(|file| file.destination).collect());
    return Some(files);
}

/// Whether removal leaves the mod's extracted library source in place.
#[derive(Clone, Copy)]
pub(crate) enum LibraryRetention
{
    Keep,
    Discard,
}

impl LibraryRetention
{
    fn is_keeping(self) -> bool
    {
        return matches!(self, LibraryRetention::Keep);
    }
}

fn directory_size(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum()
        })
        .unwrap_or(0);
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

/// The refusal for a mod whose bootstrap install is still in the game folder.
fn bootstrap_still_installed(id: &str, files: &[String]) -> AppError
{
    let names: Vec<&str> = files
        .iter()
        .map(|file| Path::new(file).file_name().and_then(OsStr::to_str).unwrap_or(file.as_str()))
        .collect();
    let listed = if names.is_empty()
    {
        "its files".to_string()
    }
    else
    {
        names.join(", ")
    };
    return AppError::Usage(format!(
        "mod `{id}` still has a bootstrap install in the game folder ({listed}); run `bootstrap-uninstall {id}` first, so those files leave with the mod"
    ));
}

/// Drop the mod's presentation record and the owner's notes, which are keyed
/// by its id: left behind, the next mod imported under that id would inherit
/// them. The files are copied to the trash first so the records stay recoverable.
fn forget_mod_records(game_root: &Path, removal: &mut ModRemoval) -> Result<(), AppError>
{
    let state = state_directory(game_root);
    let mut records = super::display_meta::read_display_meta(&state);
    let mut meta = super::mod_meta::read_mod_meta(&state);
    let has_record = records.contains_key(&removal.id);
    let has_meta = meta.contains_key(&removal.id);
    if !has_record && !has_meta
    {
        return Ok(());
    }
    let mut paths = Vec::new();
    if has_record
    {
        paths.push(super::display_meta::display_meta_path(&state));
    }
    if has_meta
    {
        paths.push(super::mod_meta::mod_meta_path(&state));
    }
    if let Some(batch) = crate::workspace::trash::copy_paths_to_trash(game_root, "mod-records", &paths)?
    {
        removal.trash_batches.push(batch);
    }
    if records.remove(&removal.id).is_some()
    {
        super::display_meta::write_display_meta(&state, &records)?;
    }
    if meta.remove(&removal.id).is_some()
    {
        super::mod_meta::write_mod_meta(&state, &meta)?;
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    include!("mod_remove_parts/tests_part_01.rs");
    include!("mod_remove_parts/tests_part_02.rs");
}
