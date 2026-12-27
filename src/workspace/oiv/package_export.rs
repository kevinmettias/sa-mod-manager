//! Exporting an imported mod's source as an `.oiv` package scaffold: the export and build requests, path validation and the build itself.

use super::{PathBuf, AppError, path_from_package_root, state_directory, safe_name, unix_now, Path, ensure_replaceable_export_folder, fs, collect_files_recursive, is_oiv_file_content, write_assembly, write_oiv_readme, write_oiv_plan};

pub(crate) fn export_oiv(request: OivExportRequest<'_>) -> Result<PathBuf, AppError>
{
    let source_root = mod_source_root(request.game_root, request.mod_id)?;
    let source_dir = match request.source_subdir
                     {
        Some(subdir) => source_root.join(path_from_package_root(subdir)?),
        None => source_root,
                     };
    if !source_dir.is_dir()
    {
        return Err(AppError::Usage(format!(
            "mod source folder not found: {}",
            source_dir.display()
        )));
    }
    let output = match request.output
                 {
        Some(path) => path.to_path_buf(),
        None => state_directory(request.game_root)
            .join("oiv")
            .join(format!("{}-{}", safe_name(request.mod_id), unix_now())),
                 };
    let context = crate::game::GameContext::resolve(request.game_root);
    let (Some(target), Some(game_name)) = (context.openiv_target(), context.openiv_game_name())
    else
    {
        return Err(AppError::Usage(
            "OpenIV export requires a loaded game package declaring `ui.openiv_target` and `ui.openiv_game_name`"
                .to_string(),
        ));
    };
    let extensions = context.openiv_extensions();
    if extensions.is_empty()
    {
        return Err(AppError::Usage(
            "OpenIV export requires a loaded game package declaring `ui.openiv_extensions`".to_string(),
        ));
    }
    let archive_extensions = context.openiv_archive_extensions();
    if archive_extensions.is_empty()
    {
        return Err(AppError::Usage(
            "OpenIV export requires a loaded game package declaring `ui.openiv_archive_extensions`".to_string(),
        ));
    }
    return build_oiv_package(OivBuildRequest {
        source_dir: &source_dir,
        archive: request.archive,
        archive_extensions,
        destination: request.destination,
        output: &output,
        includes: request.includes,
        all_files: request.all_files,
        target,
        game_name,
        extensions,
    });
}

/// Generate an OpenIV `.oiv` package scaffold from an imported mod's source.
/// This writes files and `assembly.xml` only; it never touches the game or an
/// archive. The user reviews/applies it in OpenIV.
pub(crate) struct OivExportRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) mod_id: &'a str,
    pub(crate) archive: &'a str,
    pub(crate) destination: &'a str,
    pub(crate) source_subdir: Option<&'a str>,
    pub(crate) output: Option<&'a Path>,
    /// Extra extensions or file names to include beyond the content defaults.
    pub(crate) includes: &'a [String],
    pub(crate) all_files: bool,
}

/// Core builder, kept independent of manager state so it can be tested against
/// plain folders.
/// An OpenIV package to build.
pub(crate) struct OivBuildRequest<'a>
{
    pub(crate) source_dir: &'a Path,
    pub(crate) archive: &'a str,
    /// Extensions of the archives the game's package lets an export target.
    pub(crate) archive_extensions: &'a [String],
    pub(crate) destination: &'a str,
    pub(crate) output: &'a Path,
    pub(crate) includes: &'a [String],
    pub(crate) all_files: bool,
    pub(crate) target: &'a str,
    pub(crate) game_name: &'a str,
    pub(crate) extensions: &'a [String],
}

pub(crate) fn build_oiv_package(
    request: OivBuildRequest<'_>,
) -> Result<PathBuf, AppError>
{
    let OivBuildRequest {
        source_dir,
        archive,
        archive_extensions,
        destination,
        output,
        includes,
        all_files,
        target,
        game_name,
        extensions,
    } = request;
    let archive_rel = validate_relative_path(archive, "archive")?;
    let lower_archive = archive_rel.to_ascii_lowercase();
    let is_supported_archive = lower_archive
        .rsplit_once('.')
        .is_some_and(|(_, extension)| return archive_extensions.iter().any(|known| return known == extension));
    if !is_supported_archive
    {
        return Err(AppError::Usage(format!(
            "an OpenIV package for {game_name} targets a .{} archive, got `{archive}`",
            archive_extensions.join(" or .")
        )));
    }
    let destination_rel = normalize_relative_destination(destination)?;

    let files_root = output.join("files");
    ensure_replaceable_export_folder(output, source_dir)?;
    if output.exists()
    {
        fs::remove_dir_all(output)?;
    }
    fs::create_dir_all(&files_root)?;

    let mut additions: Vec<(String, String)> = Vec::new();
    for file in collect_files_recursive(source_dir)?
    {
        if !all_files && !is_oiv_file_content(&file, includes, extensions)
        {
            continue;
        }
        let relative = file.strip_prefix(source_dir).unwrap_or(&file);
        let relative_text = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        if relative_text.is_empty()
        {
            continue;
        }
        let copied = files_root.join(relative);
        if let Some(parent) = copied.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &copied)?;
        additions.push((format!("files/{relative_text}"), format!("{destination_rel}{relative_text}")));
    }
    if additions.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no files to package under {}",
            source_dir.display()
        )));
    }
    additions.sort_by(|left, right| left.1.cmp(&right.1));

    write_assembly(output, &archive_rel, &additions, target)?;
    write_oiv_readme(output, &archive_rel, &destination_rel, &additions, game_name)?;
    write_oiv_plan(output, &archive_rel, &destination_rel, &additions)?;
    return Ok(output.to_path_buf());
}

/// A game-relative path that must not escape the install root.
pub(super) fn validate_relative_path(value: &str, label: &str) -> Result<String, AppError>
{
    let path = path_from_package_root(value)
        .map_err(|err| AppError::Usage(format!("invalid {label} path `{value}`: {err}")))?;
    let text = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    return Ok(text);
}

pub(super) fn normalize_relative_destination(value: &str) -> Result<String, AppError>
{
    let trimmed = value.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "."
    {
        return Ok(String::new());
    }
    let path = path_from_package_root(&trimmed)
        .map_err(|err| AppError::Usage(format!("invalid destination `{value}`: {err}")))?;
    let text = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    return Ok(if text.is_empty() { String::new() } else { format!("{text}/") });
}

pub(super) fn mod_source_root(game_root: &Path, mod_id: &str) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let value = crate::parsing::read_mod_config_value(&path)?;
    let Some(source) = value.get("source_root").and_then(serde_json::Value::as_str) else {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}` has no source_root; import it first"
        )));
    };
    return Ok(PathBuf::from(source));
}
