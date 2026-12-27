//! Building a package for the game's modding tool from a mod of the library: which files it takes,
//! where they go in the archive, and the folder it is written to.

use super::{
    AppError, Deserialize, Path, PathBuf, ToolPackageSpec, ask, collect_files_recursive,
    ensure_replaceable_export_folder, fs, is_packaged_content, path_from_package_root, safe_name, state_directory,
    unix_now,
};

/// Write a package for the tool of the game from an imported mod's source. This writes the package
/// only; it never touches the game or an archive. The user reviews and applies it in the tool.
pub fn export_tool_package(request: ToolPackageExportRequest<'_>) -> Result<PathBuf, AppError>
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
    let context = crate::game::GameContext::resolve(request.game_root);
    let Some(format) = context.tool_package() else
    {
        return Err(AppError::Usage(
            "the package of this game says nothing about packages of a modding tool".to_string(),
        ));
    };
    let missing = |field: &str| {
        return AppError::Usage(format!(
            "an {} needs a loaded game package that declares `ui.{field}`",
            format.label()
        ));
    };
    let target = context.tool_package_target().ok_or_else(|| return missing("tool_package_target"))?;
    let game_name = context.tool_package_game_name().ok_or_else(|| return missing("tool_package_game_name"))?;
    let extensions = context.tool_package_extensions();
    if extensions.is_empty()
    {
        return Err(missing("tool_package_extensions"));
    }
    let archive_extensions = context.tool_package_archive_extensions();
    if archive_extensions.is_empty()
    {
        return Err(missing("tool_package_archive_extensions"));
    }
    let output = match request.output
    {
        Some(path) => path.to_path_buf(),
        None => state_directory(request.game_root)
            .join(&format.extension)
            .join(format!("{}-{}", safe_name(request.mod_id), unix_now())),
    };
    return build_tool_package(ToolPackageBuildRequest {
        format,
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

/// Which mod to package, and where its files go.
pub struct ToolPackageExportRequest<'a>
{
    pub game_root: &'a Path,
    pub mod_id: &'a str,
    pub archive: &'a str,
    pub destination: &'a str,
    pub source_subdir: Option<&'a str>,
    pub output: Option<&'a Path>,
    /// Extra extensions or file names to include beyond the content defaults.
    pub includes: &'a [String],
    pub all_files: bool,
}

/// A package to build, kept independent of manager state so it can be tested against plain folders.
pub(crate) struct ToolPackageBuildRequest<'a>
{
    pub(crate) format: &'a ToolPackageSpec,
    pub(crate) source_dir: &'a Path,
    pub archive: &'a str,
    /// Extensions of the archives the game's package lets an export target.
    pub(crate) archive_extensions: &'a [String],
    pub destination: &'a str,
    pub output: &'a Path,
    pub includes: &'a [String],
    pub all_files: bool,
    pub target: &'a str,
    pub game_name: &'a str,
    pub extensions: &'a [String],
}

/// One file of the mod: where it is, and its path below the source folder.
struct PackagedFile
{
    file: PathBuf,
    relative: String,
}

/// The texts a module writes for a new package.
#[derive(Deserialize)]
struct WrittenTexts
{
    files: Vec<WrittenText>,
}

#[derive(Deserialize)]
struct WrittenText
{
    name: String,
    text: String,
}

pub(crate) fn build_tool_package(request: ToolPackageBuildRequest<'_>) -> Result<PathBuf, AppError>
{
    let ToolPackageBuildRequest { format, source_dir, output, .. } = request;
    let archive = validate_relative_path(request.archive, "archive")?;
    let is_supported_archive = archive.to_ascii_lowercase().rsplit_once('.').is_some_and(|(_, extension)| {
        return request.archive_extensions.iter().any(|known| return known == extension);
    });
    if !is_supported_archive
    {
        return Err(AppError::Usage(format!(
            "an {} for {} targets a .{} archive, got `{}`",
            format.label(),
            request.game_name,
            request.archive_extensions.join(" or ."),
            request.archive
        )));
    }
    let destination = normalize_relative_destination(request.destination)?;
    ensure_replaceable_export_folder(output, source_dir, format)?;
    let files = packaged_files(&request)?;
    let additions: Vec<serde_json::Value> = files
        .iter()
        .map(|file| {
            return serde_json::json!({
                "source": format!("{}/{}", format.content_folder, file.relative),
                "destination": format!("{destination}{}", file.relative),
            });
        })
        .collect();
    let texts = written_texts(
        format,
        source_dir,
        &serde_json::json!({
            "action": "write",
            "target": request.target,
            "game_name": request.game_name,
            "archive": archive,
            "destination": destination,
            "additions": additions,
        }),
    )?;

    if output.exists()
    {
        fs::remove_dir_all(output)?;
    }
    let content = output.join(&format.content_folder);
    for packaged in &files
    {
        let copied = content.join(&packaged.relative);
        if let Some(parent) = copied.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&packaged.file, &copied)?;
    }
    for text in texts
    {
        fs::write(output.join(&text.name), text.text)?;
    }
    return Ok(output.to_path_buf());
}

/// The files of the mod an export takes, in the order of their paths.
fn packaged_files(request: &ToolPackageBuildRequest<'_>) -> Result<Vec<PackagedFile>, AppError>
{
    let mut files = Vec::new();
    for file in collect_files_recursive(request.source_dir)?
    {
        if !request.all_files && !is_packaged_content(&file, request.includes, request.extensions)
        {
            continue;
        }
        let relative = file
            .strip_prefix(request.source_dir)
            .unwrap_or(&file)
            .components()
            .map(|component| return component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        if !relative.is_empty()
        {
            files.push(PackagedFile { file, relative });
        }
    }
    if files.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no files to package under {}",
            request.source_dir.display()
        )));
    }
    files.sort_by(|left, right| return left.relative.cmp(&right.relative));
    return Ok(files);
}

/// The texts the module writes for a new package. It may only fill the files its package names,
/// and the manifest has to be one of them: without it nothing says the folder is an export.
fn written_texts(
    format: &ToolPackageSpec,
    source_dir: &Path,
    request: &serde_json::Value,
) -> Result<Vec<WrittenText>, AppError>
{
    let answer = ask(format, source_dir, request)?;
    let wrong = |reason: String| {
        return AppError::Tool(format!("plugin `{}` answered `write` wrongly: {reason}", format.plugin.id));
    };
    let texts: WrittenTexts = serde_json::from_value(answer).map_err(|err| return wrong(err.to_string()))?;
    for text in &texts.files
    {
        if text.name != format.manifest && !format.other_files.contains(&text.name)
        {
            return Err(wrong(format!("`{}` is not a file its tool-package.toml names", text.name)));
        }
    }
    if !texts.files.iter().any(|text| return text.name == format.manifest)
    {
        return Err(wrong(format!("it has no `{}`", format.manifest)));
    }
    return Ok(texts.files);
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
