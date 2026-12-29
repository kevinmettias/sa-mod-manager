//! Hex editors and memory tools of other makers: which of them are here, and opening a file at a
//! place, a template or a memory table in one. The packages describe the tools.

use crate::capabilities::byte_tools::{ByteTool, Opening, byte_tools};
use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::game_launch::{expand_environment, launch_external_tool_from_arguments};
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, fs, write_bytes_atomic};
use crate::reporting::absolute_path;
use crate::settings::manager_config_directory;

mod exported_notes;
mod counted_places;
mod exported_template;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::exported_notes::exported_notes;
pub use self::exported_template::exported_template;

const CHOSEN_FILE: &str = "byte-tools.json";

/// A tool that a package describes, and its program when it is on this computer.
#[derive(Clone, Debug)]
pub struct FoundTool
{
    pub tool: ByteTool,
    pub program: Option<PathBuf>,
}

/// What was started, for the person to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartedTool
{
    pub name: String,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    /// What the tool could not be told, and the person does there by hand.
    pub left_to_do: Option<String>,
}

/// What to open in a tool.
#[derive(Clone, Copy, Default)]
pub struct ToolRequest<'a>
{
    /// Its id; the first that is here and can do it when none is asked for.
    pub tool: Option<&'a str>,
    pub file: Option<&'a Path>,
    pub place: Option<u64>,
    pub length: Option<u64>,
    /// The names a package has for the places of the file, handed over as a template.
    pub fields: Option<&'a AnnotatedLayout>,
    pub table: Option<&'a Path>,
}

fn chosen_path() -> Option<PathBuf>
{
    return manager_config_directory().map(|folder| return folder.join(CHOSEN_FILE));
}

/// The programs that the person named for tools that are not at a usual place.
fn chosen_programs() -> BTreeMap<String, PathBuf>
{
    let text = chosen_path().and_then(|path| return fs::read_to_string(path).ok());
    return text.and_then(|text| return serde_json::from_str(&text).ok()).unwrap_or_default();
}

/// Remember where the program of a tool is.
pub fn choose_program(tool: &str, program: &Path) -> Result<(), AppError>
{
    let known = byte_tools()?;
    if !known.iter().any(|known| return known.id == tool)
    {
        let ids: Vec<&str> = known.iter().map(|known| return known.id.as_str()).collect();
        return Err(AppError::Usage(format!("no package describes a tool `{tool}`; there are {}", ids.join(", "))));
    }
    if !program.is_file()
    {
        return Err(AppError::Usage(format!("{} is not a program", program.display())));
    }
    let path = chosen_path().ok_or_else(|| return AppError::Usage("the manager has no folder of its own here".to_string()))?;
    let mut chosen = chosen_programs();
    chosen.insert(tool.to_string(), absolute_path(program.to_path_buf()));
    let text = serde_json::to_vec_pretty(&chosen).map_err(|err| return AppError::Tool(format!("write {CHOSEN_FILE}: {err}")))?;
    return write_bytes_atomic(&path, &text);
}

/// Every tool the packages describe.
pub fn found_tools() -> Result<Vec<FoundTool>, AppError>
{
    let chosen = chosen_programs();
    let found = byte_tools()?.into_iter().map(|tool| {
        let usual = tool.programs.iter().map(|program| return PathBuf::from(expand_environment(program)));
        let program = chosen.get(&tool.id).cloned().into_iter().chain(usual).find(|program| return program.is_file());
        return FoundTool { tool, program };
    });
    return Ok(found.collect());
}

fn can_do(tool: &ByteTool, request: &ToolRequest<'_>) -> bool
{
    return if request.table.is_some() { !tool.table.is_empty() } else { !tool.file.is_empty() };
}

/// The tool for a request: the one that is asked for, or of those that are here the one that can be
/// told the most.
fn tool_for(tools: Vec<FoundTool>, request: &ToolRequest<'_>) -> Result<(ByteTool, PathBuf), AppError>
{
    let names = |tools: &[FoundTool]| return tools.iter().map(|found| return found.tool.id.clone()).collect::<Vec<_>>().join(", ");
    if let Some(asked) = request.tool
    {
        let known = names(&tools);
        let found = tools.into_iter().find(|found| return found.tool.id == asked);
        let found = found.ok_or_else(|| return AppError::Usage(format!("no package describes a tool `{asked}`; there are {known}")))?;
        let program = found.program.ok_or_else(|| {
            return AppError::Usage(format!(
                "{} is not at a usual place; say where it is with `hex tools --set {asked} <program>`",
                found.tool.name
            ));
        })?;
        return Ok((found.tool, program));
    }
    let known = names(&tools);
    let mut able: Vec<(ByteTool, PathBuf)> = tools
        .into_iter()
        .filter(|found| return can_do(&found.tool, request))
        .filter_map(|found| return found.program.map(|program| return (found.tool, program)))
        .collect();
    able.sort_by_key(|(tool, _)| {
        let takes_place = request.place.is_none() || tool.goes_to_places();
        let takes_fields = request.fields.is_none() || !tool.template.is_empty();
        return (!takes_place, !takes_fields);
    });
    return able.into_iter().next().ok_or_else(|| {
        return AppError::Usage(format!(
            "none of the tools that could open this is here ({known}); install one, or say where it is with `hex tools --set <tool> <program>`"
        ));
    });
}

/// Write the template for `fields` where the tool can read it.
fn write_template(fields: &AnnotatedLayout, format: &str, file: Option<&Path>) -> Result<PathBuf, AppError>
{
    let folder = manager_config_directory().unwrap_or_else(std::env::temp_dir).join("byte-templates");
    let stem = file.and_then(Path::file_stem).map_or_else(|| return fields.format.clone(), |stem| return stem.to_string_lossy().into_owned());
    let path = folder.join(format!("{stem}.{format}"));
    // Without the file the places are numbers, which is right for the one that they were read from.
    let bytes = file.and_then(|file| return fs::read(file).ok()).unwrap_or_default();
    write_bytes_atomic(&path, exported_template(fields, format, &bytes)?.as_bytes())?;
    return Ok(path);
}

/// Open what is asked for in a tool.
pub fn open_in_tool(request: &ToolRequest<'_>) -> Result<StartedTool, AppError>
{
    let (tool, program) = tool_for(found_tools()?, request)?;
    let format = tool.template_format.as_deref();
    let template = match (request.fields, format)
    {
        (Some(fields), Some(format)) => Some(write_template(fields, format, request.file)?),
        _ => None,
    };
    let file = request.file.map(|file| return absolute_path(file.to_path_buf()));
    let table = request.table.map(|table| return absolute_path(table.to_path_buf()));
    let opening = Opening {
        file: file.as_deref(),
        place: request.place,
        length: request.length,
        template: template.as_deref(),
        table: table.as_deref(),
    };
    let arguments = tool.arguments(&opening)?;
    let place = request.place.filter(|_| return !tool.goes_to_places());
    let left_to_do = place.map(|place| return format!("{} cannot be told a place; go to {place:X} (hex) there", tool.name));
    launch_external_tool_from_arguments(&program, &arguments)?;
    return Ok(StartedTool { name: tool.name, program, arguments, left_to_do });
}
