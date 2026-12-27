//! `mod version` and `mod versions`: the release version update checks use, and the captured rollback versions.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, list_mod_versions, print_json_report, human_datetime, set_mod_release_version, state_directory, safe_name, read_mod_config_json};

/// `environment build|status|verify <profile>`: the copy-on-write game root.
/// Building never writes to the base install; verification reports drift.
pub(in crate::cli) fn handle_mod_versions_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod versions takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod versions needs a mod id"))?;
    let entries = list_mod_versions(&game_root, &id)?;
    if json
    {
        print_json_report(&entries)?;
        return Ok(());
    }
    if entries.is_empty()
    {
        println!("no captured versions for {id}");
        return Ok(());
    }
    println!("captured versions for {id}:");
    for entry in &entries
    {
        println!(
            "  {}  {}  {}  {} file(s)  {}",
            entry.key,
            human_datetime(entry.captured_unix),
            entry.reason,
            entry.files,
            entry
                .release_version
                .clone()
                .unwrap_or_else(|| "(version unknown)".to_string())
        );
    }
    return Ok(());
}

/// `mod version <id> [--set VERSION] [--scheme ...]`: show or set the release
/// version the update checker compares against.
pub(in crate::cli) fn handle_mod_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut set: Option<String> = None;
    let mut scheme: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--set" => set = iter.next(),
            "--scheme" => scheme = iter.next(),
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod version takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod version needs a mod id"))?;
    if set.is_some() || scheme.is_some()
    {
        let path = set_mod_release_version(&game_root, &id, set.as_deref(), scheme.as_deref())?;
        println!("mod json: {}", path.display());
        return Ok(());
    }
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    if json
    {
        let value = serde_json::json!({
            "id": config.id,
            "release_version": config.release_version,
            "version_scheme": config.version_scheme,
            "update_source": config.update_source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize mod version: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("mod: {}", config.id);
    println!(
        "release version: {}",
        config
            .release_version
            .unwrap_or_else(|| "(unknown)".to_string())
    );
    println!(
        "version scheme : {}",
        config
            .version_scheme
            .map(|scheme| scheme.id().to_string())
            .unwrap_or_else(|| "(inferred)".to_string())
    );
    if let Some(source) = config.update_source
    {
        println!(
            "update source  : {}{}",
            source.kind,
            if source.confirmed { " (confirmed)" } else { " (unconfirmed)" }
        );
        if let Some(page) = source.page_url
        {
            println!("page           : {page}");
        }
    }
    return Ok(());
}
