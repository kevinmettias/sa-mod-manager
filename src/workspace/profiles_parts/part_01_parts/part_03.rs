
pub(crate) fn copy_profile(game_root: &Path, request: ProfileCopyRequest<'_>) -> Result<(), AppError>
{
    let source_name = request.source_name;
    let dest_name = request.dest_name;
    let source = load_profile_for_edit(game_root, source_name)?;
    let dest_safe = safe_name(dest_name);
    if profile_json_path(game_root, &dest_safe).exists()
    {
        return Err(AppError::Usage(format!(
            "profile already exists: {dest_safe}"
        )));
    }
    let profile = ProfileJson {
        name: dest_safe.clone(),
        mods: source.mods,
        launch_args: source.launch_args,
        launch_env: source.launch_env,
        // Preserve hand-added fields and an explicit game root when copying.
        extra: source.extra,
        game_root_override: source.game_root_override,
        variant: source.variant,
        launch_executable: source.launch_executable,
        load_order_rules: source.load_order_rules,
    };
    copy_profile_companions(game_root, &safe_name(source_name), &dest_safe)?;
    write_profile_json(game_root, &profile)?;
    println!("copied profile {source_name} -> {dest_safe}");
    return Ok(());
}

pub(crate) struct ProfileRootSelector<'a>
{
    pub(crate) profile_name: &'a str,
    pub(crate) mod_id: &'a str,
    pub(crate) source: &'a str,
}
#[derive(Clone, Copy)]
pub(crate) enum ProfileRootEnabledState
{
    Enabled,
    Disabled,
}

impl ProfileRootEnabledState
{
    pub(crate) fn from_bool(enabled: bool) -> Self
    {
        return if enabled
        {
            Self::Enabled
        }
        else
        {
            Self::Disabled
        };
    }

    fn as_bool(self) -> bool
    {
        return matches!(self, Self::Enabled);
    }
}

fn profile_json_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return profiles_directory(game_root).join(format!("{profile_name}.json"));
}

fn profiles_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("profiles");
}

fn active_profile_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("active-profile");
}

pub(crate) struct ProfileCopyRequest<'a>
{
    pub(crate) source_name: &'a str,
    pub(crate) dest_name: &'a str,
}

fn update_profile_root_override(
    game_root: &Path,
    selector: &ProfileRootSelector<'_>,
    update: impl FnOnce(&mut ProfileRootOverride),
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, selector.profile_name)?;
    let Some(entry) = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id == selector.mod_id)
    else {
        return Err(AppError::Usage(format!(
            "mod `{}` is not in profile `{}`",
            selector.mod_id, selector.profile_name
        )));
    };
    let key = resolve_root_override_key(&entry.config, selector)?;
    update(entry.root_overrides.entry(key).or_default());
    return write_profile_json(game_root, &profile);
}

/// The key a root override is stored under. A run and every other consumer
/// look overrides up by the root's exact `source` as mod.json stores it
/// (forward slashes, packaged case), so a source typed as `cleo` or
/// `Data\Maps` is resolved to the configured root it names; a source no root
/// has is refused instead of being stored where nothing will read it. When
/// the mod config cannot be read the source is stored with normalized
/// separators.
fn resolve_root_override_key(
    config_path: &Path,
    selector: &ProfileRootSelector<'_>,
) -> Result<String, AppError>
{
    let typed = normalize_path(selector.source);
    let Ok(config) = read_mod_config_json(config_path) else {
        log_warn!(
            "mod config {} is unreadable; storing root override `{typed}` unchecked",
            config_path.display()
        );
        return Ok(typed);
    };
    if let Some(root) = config
        .install_roots
        .iter()
        .find(|root| root.source == selector.source)
    {
        return Ok(root.source.clone());
    }
    if let Some(root) = config
        .install_roots
        .iter()
        .find(|root| normalize_path(&root.source).eq_ignore_ascii_case(&typed))
    {
        return Ok(root.source.clone());
    }
    let known: Vec<&str> = config
        .install_roots
        .iter()
        .map(|root| root.source.as_str())
        .collect();
    return Err(AppError::Usage(format!(
        "mod `{}` has no install root `{}`; its roots are: {}",
        selector.mod_id,
        selector.source,
        known.join(", ")
    )));
}

/// Set or clear one ModLoader per-folder priority override for a profile.
pub(crate) fn set_profile_folder_priority(
    game_root: &Path,
    profile_name: &str,
    folder: &str,
    priority: Option<i32>,
) -> Result<PinReach, AppError>
{
    let reach = match priority
    {
        Some(priority) => pin_reach(game_root, profile_name, folder, priority)?,
        None => PinReach::Applies,
    };
    let state = state_directory(game_root);
    let mut overrides = read_modloader_overrides(&state, profile_name);
    super::modloader_priority::set_folder_priority(&mut overrides, folder, priority);
    write_modloader_overrides(&state, profile_name, &overrides)?;
    return Ok(reach);
}

/// Whether a ModLoader priority pin reaches a folder today.
#[derive(Debug, PartialEq)]
pub(crate) enum PinReach
{
    Applies,
    /// No folder of the profile's mods has the name: the pin is kept for one
    /// added later, and these are the folders it could name now.
    NoFolder(Vec<String>),
}

/// A pin reaches only a folder one of the profile's mods provides, enabled or
/// not; hiding one (`0` or below) also reaches a folder already in
/// `modloader/`. A folder typed wrong was stored and silently never applied.
fn pin_reach(game_root: &Path, profile_name: &str, folder: &str, priority: i32) -> Result<PinReach, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut folders: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        if let Ok(config) = read_mod_config_json(&entry.config)
        {
            let provided = crate::planning::modloader_folders_of(&config, &entry.root_overrides);
            folders.extend(provided);
        }
    }
    if priority <= 0
        && let Ok(entries) = fs::read_dir(game_root.join("modloader"))
    {
        for entry in entries.flatten().filter(|entry| entry.path().is_dir())
        {
            folders.insert(entry.file_name().to_string_lossy().to_string());
        }
    }
    if folders.iter().any(|known| known.eq_ignore_ascii_case(folder))
    {
        return Ok(PinReach::Applies);
    }
    return Ok(PinReach::NoFolder(folders.into_iter().collect()));
}
