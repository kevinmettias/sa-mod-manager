
/// Set or clear a per-destination winner override. The pattern matches the
/// destination path relative to the game root (bare names match file names);
/// the losing mods' copies are skipped during a run.
pub(crate) fn set_profile_winner(
    game_root: &Path,
    profile_name: &str,
    pattern: &str,
    winner: Option<&str>,
) -> Result<(), AppError>
{
    let pattern = pattern.trim();
    if pattern.is_empty()
    {
        return Err(AppError::Usage("winner pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let winner = winner.map(str::trim);
    // A winner naming a mod that is not in the profile suppresses every other
    // mod's copy of the destination and never copies one itself, so the file
    // silently stops being materialized. Reject the typo at the source.
    if let Some(winner) = winner
    {
        if winner.is_empty()
        {
            return Err(AppError::Usage("winning mod id is empty".to_string()));
        }
        if !profile
            .mods
            .iter()
            .any(|entry| entry.id.eq_ignore_ascii_case(winner))
        {
            return Err(AppError::Usage(format!(
                "profile `{profile_name}` has no mod `{winner}`; a winner must name a mod in the profile"
            )));
        }
    }
    let entry = profile
        .extra
        .entry("winners".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile winners field is not an object".to_string(),
        ));
    };
    // A run matches patterns without regard to case or separator, so one
    // spelled differently is the same claim: a new choice replaces it, or the
    // two claims (naming different mods) would suppress each other and leave
    // the file with no provider.
    let identity = crate::planning::pattern_identity(pattern);
    let same_pattern = |existing: &str| {
        return crate::planning::pattern_identity(existing) == identity;
    };
    object.retain(|existing, _| !same_pattern(existing));
    if let Some(winner) = winner
    {
        object.insert(
            pattern.to_string(),
            serde_json::Value::String(winner.to_string()),
        );
    }
    if object.is_empty()
    {
        profile.extra.remove("winners");
    }
    return write_profile_json(game_root, &profile);
}

pub(crate) fn show_profile_json(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    println!("profile: {}", profile.name);
    println!("mods   : {}", profile.mods.len());
    if let Some(variant) = &profile.variant
    {
        println!("variant: {variant}");
    }
    if let Some(launcher) = &profile.launch_executable
    {
        println!("launcher: {launcher}");
    }
    let online = crate::prelude::profile_online_policy(game_root, profile_name)?;
    println!("online : {}", online.policy_name());
    if let Some(ignored) = profile
        .extra
        .get("ignore_files")
        .and_then(serde_json::Value::as_array)
    {
        let patterns: Vec<&str> = ignored
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        if !patterns.is_empty()
        {
            println!("ignore files: {}", patterns.join(", "));
        }
    }
    if let Some(skipped) = profile
        .extra
        .get("skip_files")
        .and_then(serde_json::Value::as_array)
    {
        let patterns: Vec<&str> = skipped
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        if !patterns.is_empty()
        {
            println!("skip files: {}", patterns.join(", "));
        }
    }
    if let Some(winners) = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
    {
        for (pattern, winner) in winners
        {
            if let Some(winner) = winner.as_str()
            {
                println!("winner: {pattern} = {winner}");
            }
        }
    }
    let overrides = read_modloader_overrides(&state_directory(game_root), profile_name);
    for (folder, priority) in overrides
    {
        println!("priority: {folder} = {priority}");
    }
    println!();

    let mut mods = profile.mods;
    mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });

    if mods.is_empty()
    {
        println!("no mods in profile");
        return Ok(());
    }

    print_profile_mod_entries(mods);
    return Ok(());
}

fn print_profile_mod_entries(mods: Vec<ProfileModEntry>)
{
    for entry in mods
    {
        println!(
            "{:>5}  {:8}  {:24}  {}",
            entry.load_order,
            if entry.enabled { "enabled" } else { "disabled" },
            entry.id,
            entry.config.display()
        );
    }
}

pub(crate) fn load_profile_for_edit(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileJson, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Err(AppError::Usage(format!(
            "profile json not found: {}",
            profile_path.display()
        )));
    }
    return read_profile_json(&profile_path);
}

/// The profile selected as active for this game folder, or `default` when none
/// has been chosen. Infallible: a missing or unreadable marker falls back to
/// `default`.
pub(crate) fn read_active_profile(game_root: &Path) -> String
{
    // The marker holds only a profile name; cap the read so a corrupt/oversized
    // marker falls back to `default` instead of being slurped whole.
    return match read_capped(
        &active_profile_path(game_root),
        ACTIVE_PROFILE_MARKER_MAX_BYTES,
    )
    {
        // literal: allow domain threshold is documented by the surrounding code
        Ok(text) => {
            let name = text.trim();
            if name.is_empty()
            {
                crate::settings::configured_default_profile()
            }
            else
            {
                safe_name(name)
            }
        }
        // No active profile selected yet: fall back to the configured default.
        Err(_) => crate::settings::configured_default_profile(),
    };
}

pub(crate) fn set_active_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let safe = safe_name(name);
    if !profile_json_path(game_root, &safe).exists()
    {
        return Err(AppError::Usage(format!("profile json not found: {safe}")));
    }
    before_game_state_write(game_root, "active-profile", StateWriteKind::Routine)?;
    write_text_atomic(&active_profile_path(game_root), &format!("{safe}\n"))?;
    println!("active profile: {safe}");
    return Ok(());
}

/// The launch variant a profile declares, if its file names one.
pub(crate) fn profile_variant(game_root: &Path, profile_name: &str) -> Result<Option<String>, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Ok(None);
    }
    return Ok(read_profile_json(&profile_path)?.variant);
}

/// The variant a launch of `profile_name` uses: an explicit choice (the
/// command line's `--variant`) wins, then the profile's own; `None` leaves the
/// install's first variant. Every launch path (native, VFS, a managed save
/// session's launcher check) resolves through this so they start the same
/// executable.
pub(crate) fn launch_variant(
    game_root: &Path,
    profile_name: &str,
    explicit: Option<&str>,
) -> Result<Option<String>, AppError>
{
    if let Some(variant) = explicit
    {
        return Ok(Some(variant.to_string()));
    }
    return profile_variant(game_root, profile_name);
}

/// Bind a profile to a launch variant (for example `eflc`); an empty value
/// clears it so the install default applies again.
pub(crate) fn set_profile_variant(
    game_root: &Path,
    profile_name: &str,
    variant: Option<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.variant = variant.filter(|value| !value.trim().is_empty());
    return write_profile_json(game_root, &profile);
}

/// Set (or clear) a profile's preferred launcher executable.
pub(crate) fn set_profile_launch_executable(
    game_root: &Path,
    profile_name: &str,
    launcher: Option<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.launch_executable = launcher.filter(|value| !value.trim().is_empty());
    return write_profile_json(game_root, &profile);
}

/// The launcher executable a profile declares, if its file names one.
pub(crate) fn profile_launch_executable(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<String>, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Ok(None);
    }
    return Ok(read_profile_json(&profile_path)?.launch_executable);
}

/// The launch arguments and environment for a profile, defaulting to empty when
/// the profile file is absent so the caller can surface its own missing-profile
/// error.
pub(crate) fn profile_launch_settings(
    game_root: &Path,
    profile_name: &str,
) -> Result<(Vec<String>, BTreeMap<String, String>), AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    let (profile_args, profile_env) = if profile_path.exists() {
        let profile = read_profile_json(&profile_path)?;
        (profile.launch_args, profile.launch_env)
    } else {
        (Vec::new(), BTreeMap::new())
    };
    return Ok((
        resolve_launch_args(profile_args, crate::settings::default_launch_args()),
        resolve_launch_environment(profile_env, crate::settings::default_launch_environment()),
    ));
}

/// A profile's own launch args take precedence; a profile that sets none falls
/// back to the config-level default so a global flag (e.g. `-nointro`) can apply
/// everywhere without editing each profile.
fn resolve_launch_args(profile_args: Vec<String>, defaults: &[String]) -> Vec<String>
{
    return if profile_args.is_empty()
    {
        defaults.to_vec()
    }
    else
    {
        profile_args
    };
}

/// Merge the config default launch env under the profile's own env; a key set by
/// the profile overrides the same key from the default.
fn resolve_launch_environment(
    profile_env: BTreeMap<String, String>,
    defaults: &BTreeMap<String, String>,
) -> BTreeMap<String, String>
{
    let mut merged = defaults.clone();
    merged.extend(profile_env);
    return merged;
}

pub(crate) fn set_profile_launch_args(
    game_root: &Path,
    profile_name: &str,
    args: Vec<String>,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.launch_args = args;
    write_profile_json(game_root, &profile)?;
    println!(
        "set {} launch args for profile `{profile_name}`",
        profile.launch_args.len()
    );
    return Ok(());
}

pub(crate) fn set_profile_root_override(
    game_root: &Path,
    selector: ProfileRootSelector<'_>,
    state: ProfileRootEnabledState,
) -> Result<(), AppError>
{
    update_profile_root_override(game_root, &selector, |over| {
        over.enabled = Some(state.as_bool());
    })?;
    println!(
        "set root `{}` of `{}` to {} in profile `{}`",
        selector.source,
        selector.mod_id,
        if state.as_bool() { "enabled" } else { "disabled" },
        selector.profile_name
    );
    return Ok(());
}

/// A root target as a run deploys it, normalized; refused when the run would
/// refuse it. Checked with the run's own rule, as a patch target is: a target
/// the run would refuse must not be saved to fail every later run. The game
/// folder itself (`.`) is a target.
pub(crate) fn deployable_root_target(game_root: &Path, target: &str) -> Result<String, AppError>
{
    let target = normalize_path(target);
    let relative = path_from_package_root(&target).map_err(|err| {
        AppError::Usage(format!(
            "root target `{target}` cannot be deployed; name a folder inside the game folder that Windows can create: {err}"
        ))
    })?;
    // The manager's own state folder is inside the game folder, but every run
    // blocks a copy there, so such a root would deploy nothing.
    if crate::reporting::is_in_state_directory(&game_root.join(&relative), game_root)
    {
        return Err(AppError::Usage(format!(
            "root target `{target}` is inside the manager's own state folder, which a run never writes; name a folder of the game"
        )));
    }
    return Ok(target);
}

pub(crate) fn set_profile_root_target(
    game_root: &Path,
    selector: ProfileRootSelector<'_>,
    target: &str,
) -> Result<(), AppError>
{
    let target = deployable_root_target(game_root, target)?;
    update_profile_root_override(game_root, &selector, |over| {
        over.target = Some(target.clone());
    })?;
    println!(
        "set root `{}` of `{}` to target `{target}` in profile `{}`",
        selector.source, selector.mod_id, selector.profile_name
    );
    return Ok(());
}

/// The owner's title/description for a profile, stored in `extra` so the id and
/// every state directory keyed by it stay unchanged.
pub(crate) fn read_profile_display(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileDisplay, AppError>
{
    let profile_json_path_value = profile_json_path(game_root, &safe_name(profile_name));
    let profile = read_profile_json(&profile_json_path_value)?;
    return Ok(profile_display(&profile));
}

pub(crate) fn set_profile_display(
    game_root: &Path,
    profile_name: &str,
    title: Option<&str>,
    description: Option<&str>,
) -> Result<(), AppError>
{
    let safe = safe_name(profile_name);
    let path = profile_json_path(game_root, &safe);
    let mut profile = read_profile_json(&path)?;
    if let Some(title) = title
    {
        set_extra_text(&mut profile, "display_name", title);
    }
    if let Some(description) = description
    {
        set_extra_text(&mut profile, "description", description);
    }
    return write_profile_json(game_root, &profile);
}

fn set_extra_text(profile: &mut ProfileJson, key: &str, value: &str)
{
    let trimmed = value.trim();
    if trimmed.is_empty()
    {
        profile.extra.remove(key);
        return;
    }
    profile.extra.insert(
        key.to_string(),
        serde_json::Value::String(trimmed.to_string()),
    );
}
