//! `tool-package inspect|export`: the packages a game's modding tool applies by itself, for the
//! tools whose format a loaded package knows.

use crate::prelude::{AppError, export_tool_package, inspect_tool_package, ToolPackageExportRequest, PathBuf};
use super::{usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

pub(super) fn handle_tool_package_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("tool-package needs a subcommand: inspect or export"))?;
    return match subcommand.as_str()
    {
        "inspect" => handle_tool_package_inspect_command(iter.collect()),
        "export" => handle_tool_package_export_command(iter.collect()),
        other => Err(usage_error(&format!(
            "unknown tool-package subcommand `{other}`; expected `inspect` or `export`"
        ))),
    };
}

pub(super) fn handle_tool_package_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut path: Option<PathBuf> = None;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("tool-package inspect takes exactly one package path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("tool-package inspect needs a package path"))?;
    let package = inspect_tool_package(&path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&package)
            .map_err(|err| AppError::Tool(format!("serialize tool package: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("package: {}", package.package);
    if let Some(name) = &package.name
    {
        println!("name: {name}");
    }
    if let Some(version) = &package.version
    {
        println!("version: {version}");
    }
    if let Some(author) = &package.author
    {
        println!("author: {author}");
    }
    println!("{} install target(s):", package.targets.len());
    for target in &package.targets
    {
        println!("  {} :: {}", target.archive, target.destination);
    }
    return Ok(());
}

pub(super) fn handle_tool_package_export_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let mut mod_id: Option<String> = None;
    let mut archive: Option<String> = None;
    let mut destination = String::new();
    let mut source_subdir: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut includes: Vec<String> = Vec::new();
    let mut all_files = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--archive" => {
                archive = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--archive requires the path of a game archive"))?,
                );
            }
            "--dest" => {
                destination = iter
                    .next()
                    .ok_or_else(|| usage_error("--dest requires a path inside the archive"))?;
            }
            "--source" => {
                source_subdir = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source requires a mod-relative folder"))?,
                );
            }
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a folder"))?,
                ));
            }
            "--include" => {
                includes.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--include requires an extension or file name"))?,
                );
            }
            "--all-files" => all_files = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if mod_id.is_some()
                {
                    return Err(usage_error("tool-package export takes exactly one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let mod_id = mod_id.ok_or_else(|| usage_error("tool-package export needs a mod id"))?;
    let archive = archive.ok_or_else(|| {
        let context = crate::game::GameContext::resolve(&game_root);
        let example = context
            .tool_package_archive()
            .map(|archive| return format!(", for example --archive {archive}"))
            .unwrap_or_default();
        return usage_error(&format!("tool-package export needs --archive <game archive>{example}"));
    })?;
    let path = export_tool_package(ToolPackageExportRequest {
        game_root: &game_root,
        mod_id: &mod_id,
        archive: &archive,
        destination: &destination,
        source_subdir: source_subdir.as_deref(),
        output: output.as_deref(),
        includes: &includes,
        all_files,
    })?;
    let context = crate::game::GameContext::resolve(&game_root);
    let tool = context.tool_package().map_or("the modding tool", |format| return format.tool.as_str());
    println!("package: {}", path.display());
    println!("apply it yourself in {tool}; the manager did not touch the game.");
    return Ok(());
}
