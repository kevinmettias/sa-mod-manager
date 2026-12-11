use crate::prelude::*;

/// A profile has two companion files (priority and separator state); added
/// entries are spaced 100 priorities apart.
const COMPANION_COUNT: usize = 2;
const LOAD_ORDER_STEP: i32 = 100;

const ACTIVE_PROFILE_MARKER_MAX_BYTES: u64 = 64 * 1024;

pub(crate) fn list_profiles(game_root: &Path) -> Result<(), AppError>
{
    let profiles = state_directory(game_root).join("profiles");
    if !profiles.exists()
    {
        println!("no profiles found; run `init` first");
        return Ok(());
    }

    let (found, legacy) = profile_files(&profiles)?;
    print_profile_files(found, &read_active_profile(game_root));
    if legacy > 0
    {
        println!(
            "ignored {legacy} legacy .profile file(s); only .json profiles are listed and loadable"
        );
    }
    return Ok(());
}

/// The loadable profiles plus the count of obsolete `.profile` files. The
/// legacy header-only format is not read by any command, so listing it beside a
/// modern profile would present two names for one thing (and unloadable names).
fn profile_files(profiles: &Path) -> Result<(Vec<PathBuf>, usize), AppError>
{
    let mut found = Vec::new();
    let mut legacy = 0usize;
    for entry in fs::read_dir(profiles)?
    {
        let entry = entry?;
        let path = entry.path();
        if has_extension_equal_to(&path, "json")
        {
            found.push(path);
        }
        else if has_extension_equal_to(&path, "profile")
        {
            legacy += 1;
        }
    }
    found.sort();
    return Ok((found, legacy));
}

fn print_profile_files(found: Vec<PathBuf>, active: &str)
{
    if found.is_empty()
    {
        println!("no profiles found");
    }
    else
    {
        for profile in found
        {
            let name = profile
                .file_stem()
                .and_then(OsStr::to_str)
                .unwrap_or("unknown");
            let marker = if name == active { " (active)" } else { "" };
            println!("{name}{marker}");
        }
    }
}

pub(crate) fn create_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let safe = safe_name(name);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{safe}.json"));
    if path.exists()
    {
        return Err(AppError::Usage(format!("profile already exists: {safe}")));
    }
    let profile = ProfileJson {
        name: safe.clone(),
        ..Default::default()
    };
    // Companion files left behind under this name belong to no profile.
    retire_profile_companions(game_root, &safe)?;
    write_profile_json(game_root, &profile)?;
    println!("created profile: {safe}");
    return Ok(());
}

/// Per-profile files kept beside the profile json and keyed by its name: its
/// separators and its ModLoader priority overrides. A copy, rename or delete
/// of the profile carries them with it.
fn profile_companion_files(game_root: &Path, profile: &str) -> [PathBuf; COMPANION_COUNT]
{
    let state = state_directory(game_root);
    return [
        super::separators::separators_path(&state, profile),
        super::modloader_priority::overrides_path(&state, profile),
    ];
}

/// Give `dest` the companion files of `source`, replacing any it had.
fn copy_profile_companions(game_root: &Path, source: &str, dest: &str) -> Result<(), AppError>
{
    retire_profile_companions(game_root, dest)?;
    let source_files = profile_companion_files(game_root, source);
    let dest_files = profile_companion_files(game_root, dest);
    for (from, to) in source_files.into_iter().zip(dest_files)
    {
        if !from.is_file()
        {
            continue;
        }
        if let Some(parent) = to.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&from, &to)
            .with_context(|| format!("copy {} to {}", from.display(), to.display()))?;
    }
    return Ok(());
}

/// Move a profile's companion files to the trash, recoverable with the
/// profile json the caller trashes beside them.
fn retire_profile_companions(game_root: &Path, profile: &str) -> Result<(), AppError>
{
    let present: Vec<PathBuf> = profile_companion_files(game_root, profile)
        .into_iter()
        .filter(|path| path.is_file())
        .collect();
    crate::workspace::trash::move_paths_to_trash(game_root, "profiles", &present)?;
    return Ok(());
}

pub(crate) fn write_profile_json(game_root: &Path, profile: &ProfileJson) -> Result<(), AppError>
{
    // The name becomes the file name; one that is not a plain file name (a
    // path, `..`, a drive) would move the write outside profiles/.
    let name = profile.name.as_str();
    let plain = !name.trim().is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0']);
    if !plain
    {
        return Err(AppError::Usage(format!(
            "refusing to write a profile named `{name}`: a profile name must be a plain file name"
        )));
    }
    ensure_state(game_root)?;
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", profile.name));
    write_profile_json_file(&path, game_root, profile)?;
    log_info!("profile json: {}", path.display());
    return Ok(());
}

pub(crate) fn write_profile_json_file(
    path: &Path,
    game_root: &Path,
    profile: &ProfileJson,
) -> Result<(), AppError>
{
    before_game_state_write(
        game_root,
        &format!("profile:{}", profile.name),
        StateWriteKind::Routine,
    )?;
    // Serialize with serde so the writer and the serde reader cannot drift and
    // hand-edits round-trip. The round-trip is locked by a test below.
    // Preserve a portable profile's own game root; otherwise stamp the install the
    // manager is operating in.
    let effective_game_root = profile
        .game_root_override
        .as_deref()
        .unwrap_or(game_root)
        .display()
        .to_string();
    let document = ProfileDocument {
        version: CURRENT_PROFILE_VERSION,
        name: &profile.name,
        game_root: effective_game_root,
        variant: profile.variant.as_deref(),
        launch_executable: profile.launch_executable.as_deref(),
        launch_args: &profile.launch_args,
        launch_env: &profile.launch_env,
        mods: profile.mods.iter().map(profile_mod_document).collect(),
        load_order_rules: profile.load_order_rules.clone(),
        extra: &profile.extra,
    };
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("failed to serialize profile: {err}")))?;
    return write_text_atomic(path, &format!("{text}\n"));
}

/// The profile-format version this manager writes; kept in sync with the reader's
/// `CURRENT_PROFILE_VERSION` so a written profile always round-trips.
const CURRENT_PROFILE_VERSION: u32 = 1;

#[derive(Serialize)]
struct ProfileDocument<'a>
{
    version: u32,
    name: &'a str,
    game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    launch_executable: Option<&'a str>,
    launch_args: &'a [String],
    launch_env: &'a BTreeMap<String, String>,
    mods: Vec<ProfileModDocument<'a>>,
    /// User-authored ordering rules for this profile only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    load_order_rules: Vec<crate::prelude::ProfileOrderRule>,
    /// Preserved unmodeled fields, re-emitted alongside the known ones.
    #[serde(flatten)]
    extra: &'a BTreeMap<String, serde_json::Value>,
}

#[derive(Serialize)]
struct ProfileModDocument<'a>
{
    id: &'a str,
    enabled: bool,
    load_order: i32,
    config: String,
    root_overrides: &'a BTreeMap<String, ProfileRootOverride>,
}

fn profile_mod_document(entry: &ProfileModEntry) -> ProfileModDocument<'_>
{
    return ProfileModDocument {
        id: &entry.id,
        enabled: entry.enabled,
        load_order: entry.load_order,
        config: entry.config.display().to_string(),
        root_overrides: &entry.root_overrides,
    };
}

pub(crate) fn add_mod_to_profile_json(
    game_root: &Path,
    profile_name: &str,
    config_path: &Path,
) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = if profile_path.exists() {
        read_profile_json(&profile_path)?
    } else {
        ProfileJson {
            name: profile_name.to_string(),
            ..Default::default()
        }
    };
    let config = read_mod_config_json(config_path)?;
    // A mod the profile already has keeps its place in the load order and its
    // root overrides; adding it again only puts it in the active set.
    if let Some(entry) = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(&config.id))
    {
        entry.enabled = true;
        entry.config = config_path.to_path_buf();
        return write_profile_json(game_root, &profile);
    }
    let next_order = profile
        .mods
        .iter()
        .map(|entry| entry.load_order)
        .max()
        .unwrap_or(0)
        + LOAD_ORDER_STEP;
    profile.mods.push(ProfileModEntry {
        id: config.id,
        enabled: true,
        load_order: next_order,
        config: config_path.to_path_buf(),
        ..Default::default()
    });
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return write_profile_json(game_root, &profile);
}

/// Add or remove a file pattern from the profile's ModLoader `IgnoreFiles` list.
/// The value is stored in the profile's unmodeled `extra` map, where the run
/// renderer already reads it.
pub(crate) fn set_profile_ignore_file(
    game_root: &Path,
    profile_name: &str,
    file: &str,
    ignore: ProfileModActivation,
) -> Result<(), AppError>
{
    let ignore = ignore.is_enabled();
    let file = file.trim();
    if file.is_empty()
    {
        return Err(AppError::Usage("ignore file pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("ignore_files".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(items) = entry.as_array_mut() else {
        return Err(AppError::Usage(
            "profile ignore_files field is not an array".to_string(),
        ));
    };
    let position = items.iter().position(|value| {
        value
            .as_str()
            .map(|value| value.eq_ignore_ascii_case(file))
            .unwrap_or(false)
    });
    if ignore
    {
        if position.is_none()
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else if let Some(position) = position
    {
        items.remove(position);
    }
    if items.is_empty()
    {
        profile.extra.remove("ignore_files");
    }
    return write_profile_json(game_root, &profile);
}

/// Add or remove a relative file pattern from the profile's `skip_files` list.
/// These files are not copied during a run (unlike ModLoader `IgnoreFiles`,
/// which hide a copied file from the loader).
pub(crate) fn set_profile_skip_file(
    game_root: &Path,
    profile_name: &str,
    file: &str,
    skip: ProfileModActivation,
) -> Result<(), AppError>
{
    let skip = skip.is_enabled();
    let file = file.trim();
    if file.is_empty()
    {
        return Err(AppError::Usage("skip file pattern is empty".to_string()));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("skip_files".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(items) = entry.as_array_mut() else {
        return Err(AppError::Usage(
            "profile skip_files field is not an array".to_string(),
        ));
    };
    let position = items.iter().position(|value| {
        value
            .as_str()
            .map(|value| value.eq_ignore_ascii_case(file))
            .unwrap_or(false)
    });
    if skip
    {
        if position.is_none()
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else if let Some(position) = position
    {
        items.remove(position);
    }
    if items.is_empty()
    {
        profile.extra.remove("skip_files");
    }
    return write_profile_json(game_root, &profile);
}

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
    // A winner naming a mod that is not in the profile suppresses every other
    // mod's copy of the destination and never copies one itself, so the file
    // silently stops being materialized. Reject the typo at the source.
    if let Some(winner) = winner
    {
        let winner = winner.trim();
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
    match winner
    {
        Some(winner) => {
            object.insert(
                pattern.to_string(),
                serde_json::Value::String(winner.to_string()),
            );
        }
        None => {
            object.retain(|existing, _| !existing.eq_ignore_ascii_case(pattern));
        }
    }
    if object.is_empty()
    {
        profile.extra.remove("winners");
    }
    return write_profile_json(game_root, &profile);
}

/// Set or clear one ModLoader per-folder priority override for a profile.
pub(crate) fn set_profile_folder_priority(
    game_root: &Path,
    profile_name: &str,
    folder: &str,
    priority: Option<i32>,
) -> Result<(), AppError>
{
    let state = state_directory(game_root);
    let mut overrides = read_modloader_overrides(&state, profile_name);
    match priority
    {
        Some(priority) => {
            overrides.insert(folder.to_string(), priority);
        }
        None => {
            overrides.retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        }
    }
    return write_modloader_overrides(&state, profile_name, &overrides);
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

pub(crate) fn set_profile_root_target(
    game_root: &Path,
    selector: ProfileRootSelector<'_>,
    target: &str,
) -> Result<(), AppError>
{
    let target = normalize_path(target);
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

fn profiles_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("profiles");
}

fn profile_json_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return profiles_directory(game_root).join(format!("{profile_name}.json"));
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
