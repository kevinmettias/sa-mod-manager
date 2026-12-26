//! The record of what was installed: for each package, the digest of the
//! sources its module was built from and of the module itself.

use crate::modules::MODULE_CRATES;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const RECORD_FILE: &str = "installed.toml";

/// What one package's module was built from, and what came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledModule
{
    pub source: String,
    pub module: String,
}

/// The record, by package. Empty when nothing was installed yet.
///
/// # Errors
/// When the record exists and cannot be read.
pub fn read_installed(root: &Path) -> Result<BTreeMap<String, InstalledModule>, String>
{
    let path = root.join(MODULE_CRATES).join(RECORD_FILE);
    if !path.is_file()
    {
        return Ok(BTreeMap::new());
    }
    let text =
        fs::read_to_string(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let parsed: toml::Table =
        toml::from_str(&text).map_err(|error| format!("parse {}: {error}", path.display()))?;
    let field = |entry: &toml::Value, name: &str| {
        return entry.get(name).and_then(toml::Value::as_str).unwrap_or_default().to_string();
    };
    return Ok(parsed
        .iter()
        .map(|(package, entry)| {
            let installed =
                InstalledModule { source: field(entry, "source"), module: field(entry, "module") };
            return (package.clone(), installed);
        })
        .collect());
}

/// Replace the record.
///
/// # Errors
/// When it cannot be written.
pub fn write_installed(root: &Path, installed: &BTreeMap<String, InstalledModule>) -> Result<(), String>
{
    let mut text = String::from(
        "# Written by `cargo run -p sa-mod-manager-module-builder`. Do not edit.\n",
    );
    for (package, entry) in installed
    {
        text.push_str(&format!(
            "\n[{package}]\nsource = \"{}\"\nmodule = \"{}\"\n",
            entry.source, entry.module
        ));
    }
    let path = root.join(MODULE_CRATES).join(RECORD_FILE);
    return fs::write(&path, text).map_err(|error| format!("write {}: {error}", path.display()));
}
