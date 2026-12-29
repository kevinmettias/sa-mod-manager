//! Templates that describe the format of a file, in the languages of other hex editors: where they lie on
//! this computer, which of them fit a file, and running one over it.

use crate::capabilities::byte_tools::byte_tools;
use crate::capabilities::package_store::platform_packages;
use crate::game_launch::expand_environment;
use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::settings::manager_config_directory;
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_templates::{Dialect, Includes, Template};
use std::path::Component;

#[cfg(test)]
mod tests;

/// How deep templates are looked for in a folder of them.
const DEEPEST_FOLDER: usize = 4;
/// A template is text that somebody wrote; more than this is something else.
const MOST_TEXT: u64 = 4 * 1024 * 1024;

/// A template that lies on this computer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KnownTemplate
{
    /// The name of its file, without the ending.
    pub name: String,
    pub path: PathBuf,
}

/// The person's own templates.
pub fn own_template_folder() -> Option<PathBuf>
{
    return manager_config_directory().map(|folder| return folder.join("templates"));
}

fn folders_of_tools(which: impl Fn(crate::capabilities::byte_tools::ByteTool) -> Vec<String>) -> Vec<PathBuf>
{
    let tools = byte_tools().unwrap_or_default().into_iter();
    return tools.flat_map(which).map(|folder| return PathBuf::from(expand_environment(&folder))).filter(|folder| return folder.is_dir()).collect();
}

/// The templates that packages bring along, for the files of their game.
fn folders_of_packages() -> Vec<PathBuf>
{
    let packages = platform_packages();
    let records = packages.iter().flat_map(|packages| return packages.records());
    return records.map(|record| return record.directory.join("templates")).filter(|folder| return folder.is_dir()).collect();
}

/// The folders that templates lie in: the person's own first, then those of the packages, and then those
/// of the tools that are here.
fn template_folders() -> Vec<PathBuf>
{
    let own = own_template_folder().into_iter().filter(|folder| return folder.is_dir());
    return own.chain(folders_of_packages()).chain(folders_of_tools(|tool| return tool.template_folders)).collect();
}

fn collect(folder: &Path, deeper: usize, is_wanted: fn(Dialect) -> bool, into: &mut Vec<KnownTemplate>)
{
    let Ok(entries) = fs::read_dir(folder) else
    {
        return;
    };
    for entry in entries.filter_map(Result::ok)
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|kind| return kind.is_dir())
        {
            if let Some(deeper) = deeper.checked_sub(1)
            {
                collect(&path, deeper, is_wanted, into);
            }
        }
        else if Dialect::of_file_name(&name).is_some_and(is_wanted)
        {
            let name = path.file_stem().map(|stem| return stem.to_string_lossy().into_owned()).unwrap_or(name);
            into.push(KnownTemplate { name, path });
        }
    }
}

/// Every template that is on this computer, by name.
pub fn known_templates() -> Vec<KnownTemplate>
{
    return known(|dialect| return dialect != Dialect::Script);
}

/// Every script that is on this computer, by name. They lie in the same folders as the templates.
pub fn known_scripts() -> Vec<KnownTemplate>
{
    return known(|dialect| return dialect == Dialect::Script);
}

fn known(is_wanted: fn(Dialect) -> bool) -> Vec<KnownTemplate>
{
    let mut known = Vec::new();
    for folder in template_folders()
    {
        collect(&folder, DEEPEST_FOLDER, is_wanted, &mut known);
    }
    known.sort();
    known.dedup();
    return known;
}

/// The files that templates share: beside the template, and in the folders its tool has for them.
struct Shared
{
    folders: Vec<PathBuf>,
}

impl Includes for Shared
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        let path = Path::new(path);
        // A template from somewhere else names files of its library, and none anywhere on the disk.
        if !path.components().all(|part| return matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return None;
        }
        return self.folders.iter().find_map(|folder| return text_of(&folder.join(path)).ok());
    }
}

fn text_of(path: &Path) -> Result<String, AppError>
{
    let cannot = |why: &dyn std::fmt::Display| return AppError::Usage(format!("cannot read the template {}: {why}", path.display()));
    let length = fs::metadata(path).map_err(|err| return cannot(&err))?.len();
    if length > MOST_TEXT
    {
        return Err(cannot(&"it is too long for a template"));
    }
    let bytes = fs::read(path).map_err(|err| return cannot(&err))?;
    return Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string());
}

/// The file that `asked` means: a path, or the name of a template that is known.
pub fn find_template(asked: &str) -> Result<PathBuf, AppError>
{
    return find(asked, "template", known_templates);
}

/// The same for a script.
pub fn find_script(asked: &str) -> Result<PathBuf, AppError>
{
    return find(asked, "script", known_scripts);
}

fn find(asked: &str, what: &str, known: fn() -> Vec<KnownTemplate>) -> Result<PathBuf, AppError>
{
    let path = PathBuf::from(asked);
    if path.is_file()
    {
        return Ok(path);
    }
    let known = known().into_iter().find(|known| {
        return known.name.eq_ignore_ascii_case(asked) || known.path.file_name().is_some_and(|name| return name.eq_ignore_ascii_case(asked));
    });
    return known.map(|known| return known.path).ok_or_else(|| {
        let own = own_template_folder().map(|folder| return format!(", and your own go in {}", folder.display())).unwrap_or_default();
        return AppError::Usage(format!("there is no {what} `{asked}`; name its file, or one of `hex {what}s`{own}"));
    });
}

/// Read a template and what it shares with others.
pub fn read_template(path: &Path) -> Result<Template, AppError>
{
    return match dialect_of(path)
    {
        Some(Dialect::Script) => Err(AppError::Usage(format!("{} is a script, which changes a file: `hex script` runs it", path.display()))),
        Some(dialect) => read(path, dialect),
        None => Err(AppError::Usage(format!("{} is no template: its name ends in neither .hexpat, .pat nor .bt", path.display()))),
    };
}

/// The files beside a script, and every template that is known by its name.
struct SharedWithScripts(Shared);

impl Includes for SharedWithScripts
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        let known = || return find_template(Path::new(path).file_name()?.to_str()?).ok().and_then(|path| return text_of(&path).ok());
        return self.0.text_of(path).or_else(known);
    }
}

/// Read a script. A template of the same editor is one as well, when it is to change what it finds. `first` is a
/// template that runs before the script, and whose fields the script uses.
pub fn read_script(path: &Path, first: Option<&Path>) -> Result<Template, AppError>
{
    if let Some(first) = first.filter(|first| return dialect_of(first) != Some(Dialect::Template))
    {
        return Err(AppError::Usage(format!("{} cannot run before a script: its name does not end in .bt", first.display())));
    }
    return match dialect_of(path)
    {
        Some(Dialect::Script) => {
            let before = first.map(|first| return text_of(first).map(|text| return (first.file_name().unwrap_or_default().to_string_lossy().into_owned(), text))).transpose()?;
            let before = before.as_ref().map(|(name, text)| return (name.as_str(), text.as_str()));
            Template::parse_script(&text_of(path)?, before, &SharedWithScripts(shared_with(path))).map_err(|fault| return AppError::Usage(format!("{}: {fault}", path.display())))
        }
        Some(Dialect::Template) => read(path, Dialect::Template),
        _ => Err(AppError::Usage(format!("{} is no script: its name ends in neither .1sc nor .bt", path.display()))),
    };
}

fn dialect_of(path: &Path) -> Option<Dialect>
{
    return Dialect::of_file_name(&path.file_name()?.to_string_lossy());
}

fn shared_with(path: &Path) -> Shared
{
    let beside = path.parent().map(Path::to_path_buf);
    let folders = beside.into_iter().chain(own_template_folder()).chain(folders_of_tools(|tool| return tool.include_folders));
    return Shared { folders: folders.collect() };
}

fn read(path: &Path, dialect: Dialect) -> Result<Template, AppError>
{
    return Template::parse(&text_of(path)?, dialect, &shared_with(path))
        .map_err(|fault| return AppError::Usage(format!("{}: {fault}", path.display())));
}

/// Whether the bytes are where a file of its format has them. A template that says nothing fits none.
fn fits(template: &Template, source: &dyn ByteSource) -> bool
{
    return template.magic().iter().any(|(pattern, place)| {
        let at = if *place < 0 { source.end().checked_add_signed(*place) } else { u64::try_from(*place).ok() };
        let bytes = at.and_then(|at| return source.bytes(at, pattern.length()));
        return bytes.is_some_and(|bytes| return pattern.matches(&bytes));
    });
}

/// The known templates that say they are for files like this one.
pub fn fitting_templates(source: &dyn ByteSource) -> Vec<KnownTemplate>
{
    let mut fitting = known_templates();
    fitting.retain(|known| return read_template(&known.path).is_ok_and(|template| return fits(&template, source)));
    return fitting;
}
