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
    let config_path = named_mod_config(game_root, config_path);
    let config = read_mod_config_json(&config_path)?;
    // A mod the profile already has keeps its place in the load order and its
    // root overrides; adding it again only puts it in the active set.
    if let Some(entry) = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(&config.id))
    {
        entry.enabled = true;
        entry.config = config_path;
        return write_profile_json(game_root, &profile);
    }
    // Saturating: a load order set near the integer limit must not wrap the
    // new mod to a negative order, which would load it first.
    let next_order = profile
        .mods
        .iter()
        .map(|entry| entry.load_order)
        .max()
        .unwrap_or(0)
        .saturating_add(LOAD_ORDER_STEP);
    profile.mods.push(ProfileModEntry {
        id: config.id,
        enabled: true,
        load_order: next_order,
        config: config_path,
        ..Default::default()
    });
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return write_profile_json(game_root, &profile);
}

/// The mod config a profile is given: a `mod.json` path, made absolute so the
/// profile finds it from any folder, or the id of a mod imported into this
/// game, as the other profile commands take it.
fn named_mod_config(game_root: &Path, named: &Path) -> PathBuf
{
    if !named.is_file()
    {
        let id = safe_name(&named.to_string_lossy());
        let imported = state_directory(game_root).join("mods").join(id).join("mod.json");
        if imported.is_file()
        {
            return imported;
        }
    }
    return std::path::absolute(named).unwrap_or_else(|_| named.to_path_buf());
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
    // ModLoader reads a pattern without regard to case or separator, so one
    // spelled differently is the same pattern: un-ignoring removes every
    // spelling of it, or the file stays ignored.
    let identity = |pattern: &str| pattern.trim().replace('\\', "/").to_lowercase();
    let wanted = identity(file);
    let same_pattern = |value: &serde_json::Value| value.as_str().is_some_and(|value| identity(value) == wanted);
    if ignore
    {
        if !items.iter().any(same_pattern)
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else
    {
        items.retain(|value| !same_pattern(value));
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
    // A run matches skip patterns without regard to case or separator, so
    // one spelled differently is the same pattern: un-skipping removes every
    // spelling of it, or the file stays skipped.
    let identity = crate::planning::pattern_identity(file);
    let same_pattern = |value: &serde_json::Value| {
        return value
            .as_str()
            .is_some_and(|value| crate::planning::pattern_identity(value) == identity);
    };
    if skip
    {
        if !items.iter().any(same_pattern)
        {
            items.push(serde_json::Value::String(file.to_string()));
        }
    }
    else
    {
        items.retain(|value| !same_pattern(value));
    }
    if items.is_empty()
    {
        profile.extra.remove("skip_files");
    }
    return write_profile_json(game_root, &profile);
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
#[cfg(test)]
mod load_order_limit_tests
{
    use super::*;
    use crate::prelude::FixtureValue;


    #[test]
    fn a_mod_added_after_the_highest_load_order_still_loads_last()
    {
        // A new member goes one step after the highest load order. One set
        // near the integer limit (`profile-order p m 2147483647`) overflowed:
        // a debug build panicked, and a release build wrapped the new mod to a
        // negative order, so it loaded first and lost every conflict.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-load-order-limit-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        ensure_state(&root).fixture("create state");
        let mut configs = Vec::new();
        for id in a_mod_added_after_the_highest_load_order_still_loads_last_cases()
        {
            let config = state_directory(&root).join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
            let mod_json = serde_json::json!({
                "version": 1, "id": id, "package": "x", "enabled": true, "install_roots": []
            });
            fs::write(&config, mod_json.to_string()).fixture("write mod.json");
            configs.push(config);
        }
        add_mod_to_profile_json(&root, "default", &configs[0]).fixture("add the first mod");
        let selection = super::super::membership::ProfileModSelection {
            profile_name: "default",
            mod_id: "early",
        };
        super::super::membership::set_profile_mod_order(&root, selection, i32::MAX).fixture("order it last");

        add_mod_to_profile_json(&root, "default", &configs[1]).fixture("add a mod after it");

        let profile = load_profile_for_edit(&root, "default").fixture("read profile");
        let order = |id: &str| {
            return profile.mods.iter().find(|entry| entry.id == id).fixture("member").load_order;
        };
        assert!(order("added") >= order("early"), "{:?}", profile.mods);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_mod_added_after_the_highest_load_order_still_loads_last`, declared apart from the logic that reads them.
    fn a_mod_added_after_the_highest_load_order_still_loads_last_cases() -> Vec<&'static str>
    {
        return vec!["early", "added"];
    }
}

pub(crate) struct ProfileRenameRequest<'a>
{
    pub(crate) old_name: &'a str,
    pub(crate) new_name: &'a str,
}

pub(crate) fn rename_profile(game_root: &Path, request: ProfileRenameRequest<'_>) -> Result<(), AppError>
{
    let old_name = request.old_name;
    let new_name = request.new_name;
    let old_safe = safe_name(old_name);
    if old_safe == "default"
    {
        return Err(AppError::Usage(
            "cannot rename the default profile".to_string(),
        ));
    }
    // Everything the copy would refuse is refused before the environment moves.
    load_profile_for_edit(game_root, &old_safe)?;
    let new_safe = safe_name(new_name);
    if profile_json_path(game_root, &new_safe).exists()
    {
        return Err(AppError::Usage(format!("profile already exists: {new_safe}")));
    }
    retire_profile_environment(game_root, &old_safe, "rename")?;
    copy_profile(game_root, ProfileCopyRequest { source_name: &old_safe, dest_name: new_name })?;
    let old_profile_path = profile_json_path(game_root, &old_safe);
    fs::remove_file(old_profile_path)?;
    // The copy carries the companion files; the old name keeps none.
    retire_profile_companions(game_root, &old_safe)?;
    if read_active_profile(game_root) == old_safe
    {
        set_active_profile(game_root, &safe_name(new_name))?;
    }
    println!("renamed profile {old_safe} -> {}", safe_name(new_name));
    return Ok(());
}

pub(crate) fn delete_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    let safe = safe_name(name);
    if safe == "default"
    {
        return Err(AppError::Usage(
            "cannot delete the default profile".to_string(),
        ));
    }
    let path = profile_json_path(game_root, &safe);
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "profile json not found: {}",
            path.display()
        )));
    }
    before_game_state_write(
        game_root,
        &format!("delete-profile:{safe}"),
        StateWriteKind::Destructive,
    )?;
    retire_profile_environment(game_root, &safe, "delete")?;
    crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        std::slice::from_ref(&path),
    )?;
    fs::remove_file(&path)?;
    retire_profile_companions(game_root, &safe)?;
    if read_active_profile(game_root) == safe
    {
        set_active_profile(game_root, "default")?;
    }
    println!("deleted profile: {safe}");
    return Ok(());
}

/// Move the built environment of a profile that is about to stop existing
/// under this name to the trash. An environment is a full copy of the game;
/// left behind, nothing reaches it again: gc does not, and the environment
/// views list only profiles that exist. So it moves before the profile
/// changes, and when it cannot (another run holds the lock, or the game runs
/// from it and holds its files) the profile change is refused.
fn retire_profile_environment(game_root: &Path, profile: &str, action: &str) -> Result<(), AppError>
{
    let built = super::environment_status(game_root, profile)
        .map(|status| status.built)
        .unwrap_or(false);
    if !built
    {
        return Ok(());
    }
    super::delete_environment(game_root, profile).with_context(|| {
        format!(
            "{action} profile `{profile}`: its environment could not move to the trash; close the \
             game if it runs from that environment, or wait for the other run, then retry"
        )
    })?;
    log_info!("moved the environment of profile `{profile}` to the trash");
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the profile under judgment is what these name.
    const SAMPLE_PRIORITY: i32 = 80;
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_DISPLACED_LOAD_ORDER: i32 = 150;
    const SAMPLE_LEGACY_COUNT: usize = 2;

    #[test]
    fn launch_defaults_apply_under_profile_settings()
    {
        // Explicit defaults keep this independent of the developer's config file.
        let defaults = vec!["-nointro".to_string()];
        // A profile with its own args ignores the default; an empty profile uses it.
        assert_eq!(
            resolve_launch_args(vec!["-window".to_string()], &defaults),
            vec!["-window".to_string()]
        );
        assert_eq!(resolve_launch_args(Vec::new(), &defaults), defaults);

        // Env merges with the config default as the base; a profile key overrides.
        let default_env = BTreeMap::from([
            ("A".to_string(), "1".to_string()),
            ("B".to_string(), "1".to_string()),
        ]);
        let profile_env = BTreeMap::from([
            ("B".to_string(), "2".to_string()),
            ("C".to_string(), "3".to_string()),
        ]);
        let merged = resolve_launch_environment(profile_env, &default_env);
        assert_eq!(merged.get("A").map(String::as_str), Some("1"));
        assert_eq!(merged.get("B").map(String::as_str), Some("2"));
        assert_eq!(merged.get("C").map(String::as_str), Some("3"));
    }

    #[test]
    fn active_profile_defaults_then_persists()
    {
        let game_root = test_root("active_profile");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");

        create_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "racing");
        remove_test_profile(&game_root);
    }

    #[test]
    fn set_active_rejects_unknown_profile()
    {
        let game_root = test_root("active_unknown");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let err = set_active_profile(&game_root, "ghost")
            .unwrap_err()
            .to_string();
        assert!(err.contains("profile json not found"));
        remove_test_profile(&game_root);
    }

    #[test]
    fn copy_rename_delete_lifecycle_and_default_is_protected()
    {
        let game_root = test_root("profile_lifecycle");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "base").expect("the test fixture is created before this assertion reads it");

        copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).expect("the test fixture is created before this assertion reads it");
        assert!(profile_json_path(&game_root, "clone").exists());
        assert!(copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).is_err()); // no clobber

        rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" }).expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "clone").exists());
        assert!(profile_json_path(&game_root, "renamed").exists());

        delete_profile(&game_root, "renamed").expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "renamed").exists());

        assert!(delete_profile(&game_root, "default").is_err());
        assert!(rename_profile(&game_root, ProfileRenameRequest { old_name: "default", new_name: "x" }).is_err());
        remove_test_profile(&game_root);
    }

    #[test]
    fn separators_and_modloader_priorities_follow_copy_rename_and_delete()
    {
        // Both live beside the profile, keyed by its name. A copy started
        // without them (its ModLoader priorities differed from the source's),
        // a rename left them under the old name, and a delete left them for a
        // later profile of the same name to inherit.
        let game_root = test_root("profile_companions");
        ensure_state(&game_root).fixture("create state");
        create_profile(&game_root, "base").fixture("create profile");
        let state = state_directory(&game_root);
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Visuals".to_string(),
            position: 0,
        };
        crate::workspace::write_separators(&state, "base", &[separator]).fixture("write separators");
        crate::workspace::write_modloader_overrides(
            &state,
            "base",
            &BTreeMap::from([("skygfx".to_string(), SAMPLE_PRIORITY)]),
        )
        .fixture("write priorities");
        let companions = |profile: &str| {
            return (
                crate::workspace::read_separators(&state, profile).len(),
                crate::workspace::read_modloader_overrides(&state, profile).get("skygfx").copied(),
            );
        };

        copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" })
            .fixture("copy");
        assert_eq!(companions("clone"), (1, Some(SAMPLE_PRIORITY)), "a copy carries them");
        assert_eq!(companions("base"), (1, Some(SAMPLE_PRIORITY)), "the source keeps them");

        rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" })
            .fixture("rename");
        assert_eq!(companions("renamed"), (1, Some(SAMPLE_PRIORITY)), "a rename moves them");
        assert_eq!(companions("clone"), (0, None), "nothing stays under the old name");

        delete_profile(&game_root, "renamed").fixture("delete");
        create_profile(&game_root, "renamed").fixture("create again");
        assert_eq!(companions("renamed"), (0, None), "a new profile starts clean");
        remove_test_profile(&game_root);
    }

    #[test]
    fn profile_display_survives_copy_and_does_not_touch_the_id()
    {
        let game_root = test_root("profile_display");
        ensure_state(&game_root).fixture("create state");
        create_profile(&game_root, "base").fixture("create profile");
        set_profile_display(
            &game_root,
            "base",
            Some("July Save — All Mods"),
            Some("The full July mod set."),
        )
        .fixture("set display");
        let display = read_profile_display(&game_root, "base").fixture("read display");
        assert_eq!(display.title.as_deref(), Some("July Save — All Mods"));
        assert_eq!(display.description.as_deref(), Some("The full July mod set."));
        assert!(profile_json_path(&game_root, "base").exists());

        copy_profile(
            &game_root,
            ProfileCopyRequest {
                source_name: "base",
                dest_name: "copy",
            },
        )
        .fixture("copy profile");
        let copied = read_profile_display(&game_root, "copy").fixture("read copy");
        assert_eq!(copied.title, display.title);
        assert_eq!(copied.description, display.description);
        remove_test_profile(&game_root);
    }

    #[test]
    fn deleting_active_profile_resets_active_to_default()
    {
        let game_root = test_root("delete_active");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");

        delete_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");
        remove_test_profile(&game_root);
    }

    #[test]
    fn launch_args_persist_and_survive_profile_edits()
    {
        let game_root = test_root("launch_args");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        let expected = vec!["-windowed".to_string(), "-nointro".to_string()];
        set_profile_launch_args(&game_root, "windowed", expected.clone()).expect("the test fixture is created before this assertion reads it");

        let (args, _env) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(args, expected);

        set_profile_variant(&game_root, "windowed", Some("eflc".to_string())).expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );

        // Editing the mod list (add_mod reads then rewrites) must not drop launch args.
        let config = write_minimal_mod_config(&game_root, "cleo");
        add_mod_to_profile_json(&game_root, "windowed", &config).expect("the test fixture is created before this assertion reads it");
        let (after_edit, _) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(after_edit, expected);

        // Copy carries launch args to the new profile.
        copy_profile(&game_root, ProfileCopyRequest { source_name: "windowed", dest_name: "windowed_copy" }).expect("the test fixture is created before this assertion reads it");
        let (copied, _) = profile_launch_settings(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it");
        assert_eq!(copied, expected);
        assert_eq!(
            profile_variant(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );
        set_profile_variant(&game_root, "windowed", None).expect("the test fixture is created before this assertion reads it");
        assert!(profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").is_none());
        remove_test_profile(&game_root);
    }

    #[test]
    fn adding_a_mod_the_profile_already_has_keeps_its_place_and_overrides()
    {
        // Re-adding (a storefront reinstall, a composed package re-import,
        // `profile-add`) dropped the entry and appended a fresh one: the mod
        // jumped to the end of the load order and lost its root overrides.
        let game_root = test_root("profile_readd");
        ensure_state(&game_root).fixture("create state");
        create_profile(&game_root, "p").fixture("create profile");
        let configs: Vec<PathBuf> = ["a", "m", "b"]
            .into_iter()
            .map(|id| write_minimal_mod_config(&game_root, id))
            .collect();
        for config in &configs
        {
            add_mod_to_profile_json(&game_root, "p", config).fixture("add");
        }
        let mut profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let entry = profile
            .mods
            .iter_mut()
            .find(|entry| entry.id == "m")
            .fixture("m is in the profile");
        entry.enabled = false;
        entry.root_overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: None,
            },
        );
        write_profile_json(&game_root, &profile).fixture("write profile");

        add_mod_to_profile_json(&game_root, "p", &configs[1]).fixture("add again");

        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let order: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["a", "m", "b"], "m keeps its place");
        let entry = profile.mods.iter().find(|entry| entry.id == "m").fixture("m");
        assert!(entry.root_overrides.contains_key("payload"), "m keeps its overrides");
        assert!(entry.enabled, "adding puts it in the active set");
        remove_test_profile(&game_root);
    }

    fn write_minimal_mod_config(game_root: &Path, id: &str) -> PathBuf
    {
        let path = state_directory(game_root)
            .join("mods")
            .join(id)
            .join("mod.json");
        fs::create_dir_all(path.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &path,
            format!(
                "{{\"version\":1,\"id\":\"{id}\",\"package\":\"pkg.zip\",\"enabled\":true,\"install_roots\":[]}}"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        return path;
    }

    #[test]
    fn profile_json_round_trips_through_serde()
    {
        let game_root = test_root("profile_round_trip");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let mut root_overrides = BTreeMap::new();
        root_overrides.insert(
            "cleo".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: Some("CLEO_custom".to_string()),
            },
        );
        let mut launch_env = BTreeMap::new();
        launch_env.insert("SA_TEST".to_string(), "1".to_string());
        // A hand-added custom field the manager does not model.
        let mut extra = BTreeMap::new();
        extra.insert(
            "notes".to_string(),
            serde_json::Value::String("my custom profile note".to_string()),
        );
        let profile = ProfileJson {
            name: "roundtrip".to_string(),
            mods: vec![ProfileModEntry {
                id: "cleo".to_string(),
                enabled: true,
                load_order: SAMPLE_DISPLACED_LOAD_ORDER,
                config: game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join("cleo")
                    .join("mod.json"),
                root_overrides,
            }],
            launch_args: vec!["-windowed".to_string(), "-nointro".to_string()],
            launch_env,
            extra,
            game_root_override: Some(PathBuf::from("Z:/Custom Install")),
            variant: Some("iv-ce".to_string()),
            launch_executable: Some("PlayGTAIV.exe".to_string()),
            load_order_rules: vec![ProfileOrderRule {
                before: "cleo".to_string(),
                after: "modloader".to_string(),
                ..Default::default()
            }],
        };

        write_profile_json(&game_root, &profile).expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "roundtrip").expect("the test fixture is created before this assertion reads it");

        assert_eq!(read.name, profile.name);
        assert_eq!(read.launch_args, profile.launch_args);
        assert_eq!(read.launch_env, profile.launch_env);
        assert_eq!(read.variant.as_deref(), Some("iv-ce"));
        assert_eq!(read.launch_executable.as_deref(), Some("PlayGTAIV.exe"));
        assert_eq!(read.load_order_rules.len(), 1);
        assert_eq!(read.load_order_rules[0].before, "cleo");
        assert_eq!(read.mods.len(), 1);
        assert_eq!(read.mods[0].id, "cleo");
        assert!(read.mods[0].enabled);
        assert_eq!(read.mods[0].load_order, SAMPLE_DISPLACED_LOAD_ORDER);
        let over = read.mods[0].root_overrides.get("cleo").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target.as_deref(), Some("CLEO_custom"));
        // The unmodeled field survived the write/read round-trip.
        assert_eq!(
            read.extra.get("notes").and_then(serde_json::Value::as_str),
            Some("my custom profile note")
        );
        // A portable profile's explicit game root survives the round-trip instead
        // of being overwritten with the operating install.
        assert_eq!(
            read.game_root_override,
            Some(PathBuf::from("Z:/Custom Install"))
        );
        remove_test_profile(&game_root);
    }

    #[test]
    fn legacy_bare_bool_root_override_still_reads()
    {
        let game_root = test_root("legacy_override");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let path = state_directory(&game_root)
            .join("profiles")
            .join("legacy.json");
        // Old on-disk format used a bare bool for the override value.
        fs::write(
            &path,
            concat!(
                "{\n",
                "  \"name\": \"legacy\",\n",
                "  \"mods\": [\n",
                "    { \"id\": \"cleo\", \"enabled\": true, \"load_order\": 100,\n",
                "      \"config\": \"x/mod.json\", \"root_overrides\": { \"CLEO\": false } }\n",
                "  ]\n",
                "}\n"
            ),
        )
        .expect("the test fixture is created before this assertion reads it");

        let read = load_profile_for_edit(&game_root, "legacy").expect("the test fixture is created before this assertion reads it");
        let over = read.mods[0].root_overrides.get("CLEO").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target, None);
        remove_test_profile(&game_root);
    }

    #[test]
    fn ignore_files_and_priority_overrides_round_trip()
    {
        let game_root = test_root("profile_ignore");
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![ProfileModEntry {
                    id: "winner".to_string(),
                    enabled: true,
                    load_order: SAMPLE_LOAD_ORDER,
                    config: game_root.join("mods").join("winner").join("mod.json"),
                    root_overrides: BTreeMap::new(),
                }],
                ..Default::default()
            },
        )
        .fixture("write profile");

        set_profile_ignore_file(&game_root, "p", "weapon.dat", ProfileModActivation::Enabled).fixture("ignore");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert!(profile
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .map(|items| items.iter().any(|value| value.as_str() == Some("weapon.dat")))
            .unwrap_or(false));

        set_profile_ignore_file(&game_root, "p", "WEAPON.DAT", ProfileModActivation::Disabled).fixture("unignore");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert!(!profile.extra.contains_key("ignore_files"));

        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Enabled).fixture("skip");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert_eq!(
            profile
                .extra
                .get("skip_files")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Disabled).fixture("unskip");
        assert!(!load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .contains_key("skip_files"));

        set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("winner")).fixture("winner");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert_eq!(
            profile
                .extra
                .get("winners")
                .and_then(|value| value.get("CLEO/shared.cs"))
                .and_then(serde_json::Value::as_str),
            Some("winner")
        );
        // A winner naming a mod outside the profile would suppress every copy of
        // the destination and never materialize one, so it is rejected outright.
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("missing")).is_err());
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("  ")).is_err());
        set_profile_winner(&game_root, "p", "CLEO/shared.cs", None).fixture("clear winner");
        assert!(!load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .contains_key("winners"));

        set_profile_folder_priority(&game_root, "p", "Proper Fixes", Some(SAMPLE_PRIORITY)).fixture("priority");
        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.get("Proper Fixes"), Some(&SAMPLE_PRIORITY));
        set_profile_folder_priority(&game_root, "p", "proper fixes", None).fixture("clear");
        assert!(read_modloader_overrides(&state_directory(&game_root), "p").is_empty());
        remove_test_profile(&game_root);
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_test_profile(&root);
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    #[test]
    fn choosing_a_new_winner_for_a_file_replaces_the_old_one()
    {
        // Winner patterns match without regard to case or separator, but a
        // new choice was stored beside the old one when spelled differently.
        // Two claims naming different mods suppress each other, so the file
        // stopped being deployed at all. A winner typed with a stray space
        // was also stored with it and then matched no mod.
        let game_root = test_root("profile_winner_replace");
        let entry = |id: &str| ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: game_root.join("mods").join(id).join("mod.json"),
            root_overrides: BTreeMap::new(),
        };
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![entry("a"), entry("b")],
                ..Default::default()
            },
        )
        .expect("write profile");

        set_profile_winner(&game_root, "p", "CLEO/Shared.cs", Some("a"))
            .fixture("first winner");
        set_profile_winner(&game_root, "p", "cleo\\shared.cs", Some(" b "))
            .fixture("new winner");

        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let winners = profile
            .extra
            .get("winners")
            .and_then(serde_json::Value::as_object)
            .cloned()
            .unwrap_or_default();
        assert_eq!(winners.len(), 1, "one claim for the file: {winners:?}");
        assert_eq!(winners.values().next().and_then(serde_json::Value::as_str), Some("b"));

        // Skip patterns match the same way: un-skipping a file spelled with
        // the other separator left it skipped while the command succeeded.
        set_profile_skip_file(
            &game_root,
            "p",
            "data\\Shared.dat",
            ProfileModActivation::Enabled,
        )
        .fixture("skip");
        set_profile_skip_file(
            &game_root,
            "p",
            "DATA/shared.dat",
            ProfileModActivation::Disabled,
        )
        .fixture("unskip");
        assert!(
            !load_profile_for_edit(&game_root, "p")
                .expect("read profile")
                .extra
                .contains_key("skip_files"),
            "the file is no longer skipped"
        );
        remove_test_profile(&game_root);
    }

    fn remove_test_profile(path: &Path)
    {
        if path.exists()
        {
            fs::remove_dir_all(path).fixture("the test fixture is created before this assertion reads it");
        }
    }

    #[test]
    fn an_edit_writes_back_to_the_profile_file_it_read()
    {
        // A profile copied in Explorer keeps the original's `name`. Editing
        // the copy must change the copy, not overwrite the original; and a
        // `name` that is a path must not move the write outside profiles/.
        let root = test_root("profile_edit_identity");
        ensure_state(&root).fixture("create state");
        let profiles = state_directory(&root).join("profiles");
        fs::write(profiles.join("default.json"), r#"{"name":"default","mods":[]}"#)
            .fixture("write original");
        let original = fs::read(profiles.join("default.json")).fixture("read original");
        fs::write(profiles.join("copy.json"), r#"{"name":"default","mods":[]}"#)
            .fixture("write copy");
        fs::write(profiles.join("dropped.json"), r#"{"name":"../escaped","mods":[]}"#)
            .fixture("write dropped-in profile");

        set_profile_variant(&root, "copy", Some("eflc".to_string())).fixture("edit the copy");
        assert_eq!(
            profile_variant(&root, "copy").fixture("read the copy"),
            Some("eflc".to_string()),
            "the edit lands in the file that was read"
        );
        assert_eq!(
            fs::read(profiles.join("default.json")).fixture("read original"),
            original,
            "the original profile is untouched"
        );

        set_profile_variant(&root, "dropped", Some("eflc".to_string()))
            .fixture("edit the dropped-in profile");
        assert!(
            !state_directory(&root).join("escaped.json").exists(),
            "a profile's name never moves a write outside profiles/"
        );
        assert_eq!(
            profile_variant(&root, "dropped").fixture("read"),
            Some("eflc".to_string())
        );
        remove_test_profile(&root);
    }


    #[test]
    fn a_root_override_typed_in_another_case_or_separator_still_applies()
    {
        // Roots are stored with forward slashes in their packaged case; the
        // run looks overrides up by that exact key. `cleo` or `Data\Maps`
        // typed on the command line must reach the root it names, and a
        // source no root has must be refused rather than reported as set.
        let root = test_root("profile_root_override_key");
        ensure_state(&root).fixture("create state");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": root.join("m.zip").display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true},
                {"source": "Data/Maps", "target": "data/maps", "kind": "game", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![ProfileModEntry {
                id: "m".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: config.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");

        for source in a_root_override_typed_in_another_case_or_separator_still_applies_cases()
        {
            let selector = ProfileRootSelector {
                profile_name: "default",
                mod_id: "m",
                source,
            };
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false))
                .fixture("disable the root");
        }
        let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods[0].clone();
        let roots = crate::planning::effective_install_roots(
            &read_mod_config_json(&config).fixture("read config").install_roots,
            &entry.root_overrides,
        );
        assert!(roots.is_empty(), "both roots are disabled: {:?}", roots.iter().map(|root| &root.source).collect::<Vec<_>>());

        let selector = ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source: "Textures",
        };
        assert!(
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false)).is_err(),
            "a root the mod does not have is refused"
        );
        remove_test_profile(&root);
    }


    /// Cases for `a_root_override_typed_in_another_case_or_separator_still_applies`, declared apart from the logic that reads them.
    fn a_root_override_typed_in_another_case_or_separator_still_applies_cases() -> Vec<&'static str>
    {
        return vec!["cleo", r"Data\Maps"];
    }

    #[test]
    fn listing_ignores_legacy_profile_headers()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-listing-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(profiles.join("a.json"), "{}").fixture("write fixture");
        fs::write(profiles.join("a.profile"), "version=1").fixture("write fixture");
        fs::write(profiles.join("b.profile"), "version=1").fixture("write fixture");

        let (found, legacy) = profile_files(&profiles).fixture("list");
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("a.json"));
        assert_eq!(legacy, SAMPLE_LEGACY_COUNT, "both legacy headers are counted as ignored");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_root_target_in_the_managers_state_folder_is_refused_when_set()
    {
        // `.sa-mod-manager/...` is inside the game folder, so the target was
        // stored, but every run blocks a copy into the manager's own state:
        // the root then deployed nothing, with no warning anywhere.
        let root = test_root("profile_root_target_state");
        ensure_state(&root).fixture("create state");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": root.join("m.zip").display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true}]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![ProfileModEntry {
                id: "m".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: config.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");
        let selector = ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source: "CLEO",
        };

        let refused = set_profile_root_target(&root, selector, ".SA-Mod-Manager/profiles");

        assert!(refused.is_err(), "the state folder is no deploy target");
        let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods[0].clone();
        assert!(entry.root_overrides.is_empty(), "nothing was stored: {:?}", entry.root_overrides);
        remove_test_profile(&root);
    }

    #[test]
    fn a_root_target_outside_the_game_folder_is_refused_when_set()
    {
        // A profile's root target was stored as typed. One that leaves the
        // game folder (`../outside`, a drive) was saved, then every run of the
        // profile failed part-way through copying it, while the conflict
        // views silently dropped the root. Like a patch target, it is checked
        // with the run's own rule when it is set.
        let root = test_root("profile_root_target_unsafe");
        ensure_state(&root).fixture("create state");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": root.join("m.zip").display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true}]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![ProfileModEntry {
                id: "m".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: config.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");
        let selector = || ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source: "CLEO",
        };

        for unsafe_target in a_root_target_outside_the_game_folder_is_refused_when_set_cases()
        {
            assert!(
                set_profile_root_target(&root, selector(), unsafe_target).is_err(),
                "{unsafe_target} is refused"
            );
        }
        let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods[0].clone();
        assert!(entry.root_overrides.is_empty(), "nothing was stored: {:?}", entry.root_overrides);

        set_profile_root_target(&root, selector(), r"modloader\cleo").fixture("a target in the game folder");
        let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods[0].clone();
        assert_eq!(entry.root_overrides["CLEO"].target.as_deref(), Some("modloader/cleo"));
        remove_test_profile(&root);
    }


    /// Cases for `a_root_target_outside_the_game_folder_is_refused_when_set`, declared apart from the logic that reads them.
    fn a_root_target_outside_the_game_folder_is_refused_when_set_cases() -> Vec<&'static str>
    {
        return vec!["../outside", "C:/outside"];
    }

    #[test]
    fn a_folder_priority_set_in_another_case_replaces_the_old_one()
    {
        // Clearing a folder's priority matched it without case, but setting
        // one stored the name as typed. `mymod` then `MyMod` kept both, and
        // modloader.ini took whichever key sorts last, not the newest value.
        let game_root = test_root("profile_priority_case");
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
        // literal: allow: the fixture value is the specimen under judgment
        let earlier = 50;
        // literal: allow: the fixture value is the specimen under judgment
        let newest = 10;
        set_profile_folder_priority(&game_root, "p", "mymod", Some(earlier)).fixture("priority");
        set_profile_folder_priority(&game_root, "p", "MyMod", Some(newest)).fixture("priority again");

        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.len(), 1, "one folder, one priority: {overrides:?}");
        let rendered = crate::workspace::modloader_priority::write_priority_section(
            crate::workspace::modloader_priority::PrioritySectionWrite {
                existing: "[Profiles.Default.Priority]\n",
                profile: "Default",
                // literal: allow: the fixture value is the specimen under judgment
                limit: 100,
                overrides: &overrides,
            },
        );
        assert!(rendered.contains(&format!("MyMod={newest}")), "{rendered}");
        remove_test_profile(&game_root);
    }

    #[test]
    fn deleting_or_renaming_a_profile_retires_its_environment()
    {
        // An environment is a full copy of the game (18 GB on a modded San
        // Andreas). Deleting or renaming its profile left it in deployments/
        // under the old name, where nothing reaches it again: gc does not,
        // and the environment views list only profiles that exist.
        let game_root = test_root("profile_environment_retire");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let environment_of = |profile: &str| {
            return state_directory(&game_root).join("deployments").join(profile);
        };
        for profile in deleting_or_renaming_a_profile_retires_its_environment_cases()
        {
            create_profile(&game_root, profile).fixture("create profile");
            crate::workspace::build_environment(&game_root, profile).fixture("build environment");
            assert!(environment_of(profile).join("root").is_dir(), "{profile} has an environment");
        }

        delete_profile(&game_root, "racing").fixture("delete profile");
        rename_profile(
            &game_root,
            ProfileRenameRequest {
                old_name: "touring",
                new_name: "cruising",
            },
        )
        .fixture("rename profile");

        assert!(!environment_of("racing").exists(), "the deleted profile's environment is retired");
        assert!(!environment_of("touring").exists(), "the renamed profile's old environment is retired");
        let trash = state_directory(&game_root).join("trash");
        assert!(trash.is_dir(), "both stay recoverable in the trash");
        remove_test_profile(&game_root);
    }


    /// Cases for `deleting_or_renaming_a_profile_retires_its_environment`, declared apart from the logic that reads them.
    fn deleting_or_renaming_a_profile_retires_its_environment_cases() -> Vec<&'static str>
    {
        return vec!["racing", "touring"];
    }
    const FILES_CLAIMED: usize = 2;
    #[test]
    fn a_winner_or_skip_respelled_as_a_run_reads_it_replaces_the_old_one()
    {
        // A run reads `./data/x.cfg` as `data/x.cfg` and folds case beyond
        // ASCII. Setting a winner compared spellings ASCII-only and kept the
        // `./`, so a new choice for `машина.dff` after one for `МАШИНА.dff`
        // was stored beside it: the two claims named different mods,
        // suppressed each other, and the file was deployed by neither.
        let game_root = test_root("profile_winner_respelled");
        // One claim for the model and one for the config.
        let entry = |id: &str| ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: game_root.join("mods").join(id).join("mod.json"),
            root_overrides: BTreeMap::new(),
        };
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![entry("a"), entry("b")],
                ..Default::default()
            },
        )
        .fixture("write profile");
        let winners = || {
            return load_profile_for_edit(&game_root, "p")
                .fixture("read profile")
                .extra
                .get("winners")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
        };

        set_profile_winner(&game_root, "p", "models/МАШИНА.dff", Some("a")).fixture("first winner");
        set_profile_winner(&game_root, "p", "models/машина.dff", Some("b")).fixture("new winner");
        assert_eq!(winners().len(), 1, "one claim for the file: {:?}", winners());
        set_profile_winner(&game_root, "p", "./data/x.cfg", Some("a")).fixture("first winner");
        set_profile_winner(&game_root, "p", "data/x.cfg", Some("b")).fixture("new winner");
        assert_eq!(winners().len(), FILES_CLAIMED, "one claim for each file: {:?}", winners());

        set_profile_skip_file(&game_root, "p", "./ДАННЫЕ/x.dat", ProfileModActivation::Enabled).fixture("skip");
        set_profile_skip_file(&game_root, "p", "данные/x.dat", ProfileModActivation::Disabled).fixture("unskip");
        assert!(
            !load_profile_for_edit(&game_root, "p").fixture("read profile").extra.contains_key("skip_files"),
            "the file is no longer skipped"
        );
        remove_test_profile(&game_root);
    }
    #[test]
    fn unignoring_a_file_removes_every_spelling_of_it()
    {
        // ModLoader reads `data\\x.cfg` and `data/x.cfg` as one pattern, and
        // un-skipping already removes every spelling of a skip. Un-ignoring
        // compared the text as typed and removed one match: under the other
        // separator, or with a second spelling in the list, the file stayed
        // ignored while the command reported success.
        let game_root = test_root("profile_unignore_spellings");
        write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), ..Default::default() })
            .fixture("write profile");
        let ignored = || {
            return load_profile_for_edit(&game_root, "p")
                .fixture("read profile")
                .extra
                .get("ignore_files")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
        };
        set_profile_ignore_file(&game_root, "p", "data/handling.cfg", ProfileModActivation::Enabled).fixture("ignore");
        set_profile_ignore_file(&game_root, "p", "DATA\\handling.cfg", ProfileModActivation::Enabled)
            .fixture("ignore again under another spelling");
        assert_eq!(ignored().len(), 1, "one pattern for one file: {:?}", ignored());
        let mut profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        if let Some(items) = profile.extra.get_mut("ignore_files").and_then(serde_json::Value::as_array_mut)
        {
            items.push(serde_json::Value::String("Data/Handling.cfg".to_string()));
        }
        write_profile_json(&game_root, &profile).fixture("a second spelling added by hand");

        set_profile_ignore_file(&game_root, "p", "data\\handling.cfg", ProfileModActivation::Disabled).fixture("unignore");

        assert!(ignored().is_empty(), "the file is no longer ignored: {:?}", ignored());
        remove_test_profile(&game_root);
    }
    const PINNED: i32 = 90;
    #[test]
    fn a_priority_pin_must_name_a_folder_of_the_profiles_mods()
    {
        // A run applies a ModLoader priority pin only to a folder one of the
        // profile's mods provides. `profile-priority p 100_modhh 90` (a typo)
        // was stored without a word and never applied, so the order the user
        // asked for silently did not happen. It is still kept (a mod providing
        // it may come later), but the caller now learns it reaches nothing.
        let game_root = test_root("profile_priority_folder");
        let config = game_root.join("mods").join("pack").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "pack", "package": "x", "enabled": true,
                "install_roots": [{"source": ".", "target": "modloader/Pack", "kind": "modloader", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write mod.json");
        let entry = ProfileModEntry {
            id: "pack".to_string(),
            enabled: true,
            load_order: 0,
            config: config.clone(),
            root_overrides: BTreeMap::new(),
        };
        write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), mods: vec![entry], ..Default::default() })
            .fixture("write profile");

        let typo = set_profile_folder_priority(&game_root, "p", "Pakc", Some(PINNED)).fixture("pin a typo");
        assert_eq!(typo, PinReach::NoFolder(vec!["Pack".to_string()]), "the typo reaches no folder");
        let pinned = set_profile_folder_priority(&game_root, "p", "pack", Some(PINNED)).fixture("pin the folder");
        assert_eq!(pinned, PinReach::Applies, "a folder of the profile's mod");
        set_profile_folder_priority(&game_root, "p", "Pakc", None).fixture("clear the typo");
        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.values().copied().collect::<Vec<_>>(), vec![PINNED], "{overrides:?}");
        remove_test_profile(&game_root);
    }
    #[test]
    fn a_profile_whose_environment_cannot_be_retired_keeps_its_name()
    {
        // While another run holds the lock, or the game runs from the
        // environment and holds its files open, the environment cannot move
        // to the trash. Deleting or renaming the profile went ahead anyway and
        // left the environment under a name no profile has, where nothing
        // reaches it again.
        let game_root = test_root("profile_environment_busy");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let environment_of = |profile: &str| {
            return state_directory(&game_root).join("deployments").join(profile).join("root");
        };
        for profile in deleting_or_renaming_a_profile_retires_its_environment_cases()
        {
            create_profile(&game_root, profile).fixture("create profile");
            crate::workspace::build_environment(&game_root, profile).fixture("build environment");
        }

        let lock = acquire_run_lock(&game_root).fixture("hold the run lock");
        let deleted = delete_profile(&game_root, "racing");
        let renamed = rename_profile(
            &game_root,
            ProfileRenameRequest {
                old_name: "touring",
                new_name: "cruising",
            },
        );
        drop(lock);

        assert!(deleted.is_err(), "the delete is refused while the environment is busy");
        assert!(renamed.is_err(), "the rename is refused while the environment is busy");
        for profile in deleting_or_renaming_a_profile_retires_its_environment_cases()
        {
            assert!(profile_json_path(&game_root, profile).is_file(), "{profile} still exists");
            assert!(environment_of(profile).is_dir(), "{profile} keeps its environment");
        }
        assert!(!profile_json_path(&game_root, "cruising").exists(), "no half-renamed profile");
        remove_test_profile(&game_root);
    }
}
