use crate::prelude::*;

/// What removing an imported mod would delete or edit.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModRemoval
{
    pub(crate) id: String,
    pub(crate) config_dir: Option<PathBuf>,
    pub(crate) library_dir: Option<PathBuf>,
    pub(crate) local_package_dir: Option<PathBuf>,
    pub(crate) profiles: Vec<String>,
    pub(crate) bytes: u64,
    pub(crate) trash_batches: Vec<PathBuf>,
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
        bytes: 0,
        trash_batches: Vec::new(),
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
            if !path.is_file() || path.extension().and_then(OsStr::to_str) != Some("json")
            {
                continue;
            }
            let Ok(profile) = read_profile_json(&path) else {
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
    keep_library: bool,
) -> Result<ModRemoval, AppError>
{
    let mut removal = plan_mod_removal(game_root, mod_id)?;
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
    )? {
        removal.trash_batches.push(batch);
    }
    for profile_name in removal.profiles.clone()
    {
        let path = profiles_dir.join(format!("{profile_name}.json"));
        let mut profile = read_profile_json(&path)?;
        let before = profile.mods.len();
        profile.mods.retain(|member| {
            !(member.id == removal.id
                || member
                    .config
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(OsStr::to_str)
                    == Some(removal.id.as_str()))
        });
        if profile.mods.len() != before
        {
            write_profile_json_file(&path, game_root, &profile)?;
        }
    }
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn removal_drops_profile_entries_and_directories()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("probe")).expect("create fixture");
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .expect("create fixture");
        fs::create_dir_all(state.join("local-packages").join("probe"))
            .expect("create fixture");
        fs::write(
            state.join("local-packages").join("probe").join("manifest.json"),
            "{}",
        )
        .expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("keep.json"),
            format!(
                r#"{{"version":1,"name":"keep","game_root":"{}","mods":[{{"id":"probe","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let removal = remove_mod(&root, "probe", false).expect("remove");
        assert_eq!(removal.profiles, vec!["keep".to_string()]);
        assert!(!state.join("mods").join("probe").exists());
        assert!(!state.join("library").join("probe").exists());
        assert!(!state.join("local-packages").join("probe").exists());
        let profile = fs::read_to_string(state.join("profiles").join("keep.json"))
            .expect("read profile");
        assert!(!profile.contains("probe"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
