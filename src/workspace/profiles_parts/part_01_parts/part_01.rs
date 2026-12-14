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
