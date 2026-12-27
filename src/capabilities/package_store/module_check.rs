//! Whether the plugin sandbox can run the WebAssembly modules a package
//! declares, found out without running them.

use super::{parse_toml_table, validate_relative_destination};
use crate::prelude::*;
use sa_mod_manager_plugin_contract::MODULE_CONTRACT;
use sa_mod_manager_plugin_host::check_module;

/// The lists of `codecs.toml` and `plugins.toml` whose entries name a module.
const DECLARING_LISTS: [(&str, &str); 3] =
    [("codecs.toml", "codec"), ("codecs.toml", "builtin"), ("plugins.toml", "plugin")];

/// One declared module, and everything that keeps the sandbox from running it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ModuleCheck
{
    /// The package file with the declaration.
    pub(crate) declared_in: String,
    /// The id of the codec or plugin, or the family of codec ids.
    pub(crate) name: String,
    pub(crate) module: String,
    pub(crate) problems: Vec<String>,
}

/// Every module the package folder declares. A declaration that cannot be read
/// at all is left to the loader, which refuses the file.
pub(super) fn check_modules(directory: &Path) -> Vec<ModuleCheck>
{
    let mut checks = Vec::new();
    // Several declarations usually share one module file.
    let mut file_problems: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for (file, list) in DECLARING_LISTS
    {
        let Ok(root) = parse_toml_table(&directory.join(file)) else
        {
            continue;
        };
        let entries = root.get(list).and_then(toml::Value::as_array).cloned().unwrap_or_default();
        for entry in entries.iter().filter_map(toml::Value::as_table)
        {
            let module = text_of(entry, "module").replace('\\', "/");
            let mut problems = Vec::new();
            problems.extend(MODULE_CONTRACT.check(text_of(entry, "contract")).err());
            match contained_module(directory, &module)
            {
                Ok(path) => problems.extend(
                    file_problems.entry(path).or_insert_with_key(|path| return check_module(path)).clone(),
                ),
                Err(problem) => problems.push(problem),
            }
            checks.push(ModuleCheck {
                declared_in: file.to_string(),
                name: declared_name(entry),
                module,
                problems,
            });
        }
    }
    return checks;
}

fn text_of<'a>(entry: &'a toml::Table, key: &str) -> &'a str
{
    return entry.get(key).and_then(toml::Value::as_str).unwrap_or_default();
}

fn declared_name(entry: &toml::Table) -> String
{
    let id = text_of(entry, "id");
    if id.is_empty()
    {
        return format!("{}.*{}", text_of(entry, "namespace"), text_of(entry, "suffix"));
    }
    return id.to_string();
}

/// The module file, as long as it is a file of this package.
fn contained_module(directory: &Path, module: &str) -> Result<PathBuf, String>
{
    if module.trim_matches('/').is_empty()
    {
        return Err("it names no module file".to_string());
    }
    validate_relative_destination("module", module)?;
    let path = directory.join(module);
    if !path.is_file()
    {
        return Err("the file is not in the package".to_string());
    }
    let is_inside = directory
        .canonicalize()
        .and_then(|root| return path.canonicalize().map(|file| return file.starts_with(root)))
        .map_err(|err| return format!("cannot find {}: {err}", path.display()))?;
    if !is_inside
    {
        return Err("the file lies outside the package folder".to_string());
    }
    return Ok(path);
}
