//! `byte-tools.toml`: hex editors and memory tools of other makers, how the manager finds one and what
//! it says to it to open a file at a place, with a template, or a memory table.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::package_store::{PackageOutcome, platform_packages};
use crate::prelude::*;

const BYTE_TOOLS_FILE: &str = "byte-tools.toml";

/// What stands in braces in an argument, and is filled in when the tool is started.
const BLANKS: [&str; 7] = ["file", "place", "last", "length", "template", "template_name", "table"];

/// The languages of templates that the manager can write a layout in.
const TEMPLATE_FORMATS: [&str; 2] = ["hexpat", "bt"];

/// One tool, as a package describes it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ByteTool
{
    pub id: String,
    pub name: String,
    pub website: Option<String>,
    /// Where its program usually is, the best first. `%NAME%` stands for a variable of the system.
    pub programs: Vec<String>,
    /// The arguments that open a file.
    #[serde(default)]
    pub file: Vec<String>,
    /// What is added to go to a place in it. Without this the tool cannot be told one.
    #[serde(default)]
    pub place: Vec<String>,
    /// What is added instead to select a stretch.
    #[serde(default)]
    pub selection: Vec<String>,
    /// What is added to run a template over the file.
    #[serde(default)]
    pub template: Vec<String>,
    /// The language of its templates: `hexpat` or `bt`.
    pub template_format: Option<String>,
    /// The folders its templates lie in on this computer, and the ones with what they share. `%NAME%`
    /// stands for a variable of the system here too.
    #[serde(default)]
    pub template_folders: Vec<String>,
    #[serde(default)]
    pub include_folders: Vec<String>,
    /// The arguments that open a memory table.
    #[serde(default)]
    pub table: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolsSchema
{
    tool: Vec<ByteTool>,
}

/// What a tool is asked to open.
#[derive(Clone, Copy, Debug, Default)]
pub struct Opening<'a>
{
    pub file: Option<&'a Path>,
    pub place: Option<u64>,
    pub length: Option<u64>,
    pub template: Option<&'a Path>,
    pub table: Option<&'a Path>,
}

impl ByteTool
{
    fn check(&self) -> Result<(), String>
    {
        if self.programs.is_empty()
        {
            return Err("it names no program".to_string());
        }
        if self.file.is_empty() && self.table.is_empty()
        {
            return Err("it opens neither a file nor a memory table".to_string());
        }
        let is_known_format = |format: &String| return TEMPLATE_FORMATS.contains(&format.as_str());
        if self.template.is_empty() == self.template_format.as_ref().is_some_and(is_known_format)
        {
            return Err(format!("`template` needs a `template_format`, one of {}", TEMPLATE_FORMATS.join(" and ")));
        }
        let arguments = [&self.file, &self.place, &self.selection, &self.template, &self.table];
        for argument in arguments.into_iter().flatten()
        {
            if let Some(strange) = blanks_of(argument).find(|blank| return !BLANKS.contains(blank))
            {
                return Err(format!("`{{{strange}}}` is not filled in; there are {}", BLANKS.map(|blank| return format!("{{{blank}}}")).join(", ")));
            }
        }
        return Ok(());
    }

    /// Whether it can be told to go to a place.
    #[must_use]
    pub fn goes_to_places(&self) -> bool
    {
        return !self.place.is_empty();
    }

    /// The arguments for `opening`. What the tool cannot be told is left out.
    ///
    /// # Errors
    /// When it does not open such a thing at all.
    pub fn arguments(&self, opening: &Opening<'_>) -> Result<Vec<String>, AppError>
    {
        let words = if opening.table.is_some() { &self.table } else { &self.file };
        if words.is_empty()
        {
            let what = if opening.table.is_some() { "a memory table" } else { "a file" };
            return Err(AppError::Usage(format!("{} does not open {what}", self.name)));
        }
        let mut arguments = words.clone();
        match (opening.place, opening.length)
        {
            (Some(_), Some(_)) if !self.selection.is_empty() => arguments.extend(self.selection.iter().cloned()),
            (Some(_), _) => arguments.extend(self.place.iter().cloned()),
            (None, _) => {}
        }
        if opening.template.is_some()
        {
            arguments.extend(self.template.iter().cloned());
        }
        return Ok(arguments.iter().map(|argument| return filled(argument, opening)).collect());
    }
}

/// The names in braces in `argument`.
fn blanks_of(argument: &str) -> impl Iterator<Item = &str>
{
    return argument.split('{').skip(1).filter_map(|rest| return rest.split_once('}')).map(|(blank, _)| return blank);
}

fn filled(argument: &str, opening: &Opening<'_>) -> String
{
    let path = |path: Option<&Path>| return path.map(|path| return path.display().to_string()).unwrap_or_default();
    let place = opening.place.unwrap_or_default();
    let length = opening.length.unwrap_or(1).max(1);
    let last = place.saturating_add(length).saturating_sub(1);
    let template_name = opening.template.and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
    let mut written = String::new();
    let mut rest = argument;
    // One pass, so that braces in the name of a file stay what they are.
    while let Some((before, after)) = rest.split_once('{')
    {
        let Some((blank, behind)) = after.split_once('}') else
        {
            break;
        };
        written.push_str(before);
        written.push_str(&match blank
        {
            "file" => path(opening.file),
            "place" => format!("0x{place:X}"),
            "last" => format!("0x{last:X}"),
            "length" => length.to_string(),
            "template" => path(opening.template),
            "template_name" => template_name.clone(),
            "table" => path(opening.table),
            _ => String::new(),
        });
        rest = behind;
    }
    written.push_str(rest);
    return written;
}

/// Read a `byte-tools.toml`.
///
/// # Errors
/// When a field or an argument in it is wrong.
pub fn parse_byte_tools(text: &str) -> Result<Vec<ByteTool>, AppError>
{
    let refused = |why: String| return AppError::Usage(format!("{BYTE_TOOLS_FILE}: {why}"));
    let schema: ToolsSchema = toml::from_str(text).map_err(|err| return refused(err.to_string()))?;
    let mut ids = BTreeSet::new();
    for tool in &schema.tool
    {
        tool.check().map_err(|why| return refused(format!("tool `{}`: {why}", tool.id)))?;
        if !ids.insert(tool.id.as_str())
        {
            return Err(refused(format!("tool `{}` is there twice", tool.id)));
        }
    }
    return Ok(schema.tool);
}

/// The tools that the installed packages describe. One that two packages describe is taken from the first.
///
/// # Errors
/// When a `byte-tools.toml` cannot be read.
pub fn byte_tools() -> Result<Vec<ByteTool>, AppError>
{
    let mut tools: Vec<ByteTool> = Vec::new();
    let packages = platform_packages();
    for record in packages.iter().flat_map(|packages| return packages.records())
    {
        let path = record.directory.join(BYTE_TOOLS_FILE);
        if !matches!(record.outcome, PackageOutcome::Loaded(_)) || !path.is_file()
        {
            continue;
        }
        let text = fs::read_to_string(&path).map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())))?;
        let own = parse_byte_tools(&text).map_err(|err| return record.file_problem(&err))?;
        for tool in own
        {
            if !tools.iter().any(|known| return known.id == tool.id)
            {
                tools.push(tool);
            }
        }
    }
    return Ok(tools);
}
