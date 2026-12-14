/// The player's data a rebuild carries from the old environment into the new
/// one: copied aside before the old environment goes to the trash, put into
/// the new one once it is built. The copy is removed however the rebuild ends;
/// the old environment, data included, stays restorable from the trash.
struct CarriedUserData
{
    stash: Option<PathBuf>,
}

impl Drop for CarriedUserData
{
    fn drop(&mut self)
    {
        if let Some(stash) = &self.stash
        {
            let _ = fs::remove_dir_all(stash);
        }
    }
}

/// Copy aside the player's data the game wrote into the environment: the
/// adapter's game-tree user-data folders (San Andreas: CLEO's script saves).
fn stash_environment_user_data(game_root: &Path, profile_name: &str) -> Result<CarriedUserData, AppError>
{
    let mut carried = CarriedUserData { stash: None };
    let root = environment_root(game_root, profile_name);
    let folders = discover_install_at(game_root).map_or(&[][..], |install| install.adapter.game_tree_user_data_folders());
    let stash = state_directory(game_root).join("tmp").join(format!(
        "environment-user-data-{}-{}-{}",
        safe_name(profile_name),
        std::process::id(),
        unix_now()
    ));
    for folder in folders.iter().filter(|folder| root.join(folder).is_dir())
    {
        carried.stash = Some(stash.clone());
        for file in collect_files_recursive(&root.join(folder))?
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let copy = stash.join(relative);
            if let Some(parent) = copy.parent()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file, &copy).with_context(|| format!("keep {}", file.display()))?;
        }
    }
    return Ok(carried);
}

/// Put the carried data into the rebuilt environment. A file the new build
/// placed itself (a mod shipping that path) keeps the build's bytes.
fn restore_environment_user_data(game_root: &Path, profile_name: &str, carried: &CarriedUserData) -> Result<(), AppError>
{
    let Some(stash) = &carried.stash else {
        return Ok(());
    };
    let root = environment_root(game_root, profile_name);
    for file in collect_files_recursive(stash)?
    {
        let Ok(relative) = file.strip_prefix(stash) else {
            continue;
        };
        let destination = root.join(relative);
        if destination.exists()
        {
            continue;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &destination).with_context(|| format!("carry {}", destination.display()))?;
    }
    return Ok(());
}
