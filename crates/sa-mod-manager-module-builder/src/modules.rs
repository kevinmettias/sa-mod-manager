//! The packages that bring a module, and the files it is installed as.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The folder of the crates that build package modules, one per package.
pub const MODULE_CRATES: &str = "crates/package-modules";
/// Modules embedded for the codec tests, named `<package>.<codec>.wasm`.
const EMBEDDED_MODULES: &str = "crates/sa-mod-manager-builtin-codecs/modules";
/// A package's manifests that name module files, with the table each uses.
const MANIFESTS: [(&str, &str); 2] = [("plugins.toml", "plugin"), ("codecs.toml", "builtin")];

/// One package and every file its module is installed as.
pub struct PackageModule
{
    pub package: String,
    /// Relative to the repository, with forward slashes, sorted.
    pub files: Vec<String>,
}

impl PackageModule
{
    /// The crate that builds this module, relative to the repository.
    #[must_use]
    pub fn crate_directory(&self) -> PathBuf
    {
        return Path::new(MODULE_CRATES).join(&self.package);
    }

    #[must_use]
    pub fn crate_name(&self) -> String
    {
        return format!("sa-mod-manager-package-{}", self.package);
    }
}

/// The SHA-256 of a module file.
///
/// # Errors
/// When the file cannot be read.
pub fn module_digest(file: &Path) -> Result<String, String>
{
    let bytes = fs::read(file).map_err(|error| format!("read {}: {error}", file.display()))?;
    return Ok(sa_mod_manager_content_identity::sha256_bytes(&bytes));
}

/// Every package that has a module crate, in name order.
///
/// # Errors
/// When a folder or manifest cannot be read, or a crate has no package that
/// names a module.
pub fn package_modules(root: &Path) -> Result<Vec<PackageModule>, String>
{
    let mut names: Vec<String> = folder_names(&root.join(MODULE_CRATES))?
        .into_iter()
        .filter(|name| return root.join(MODULE_CRATES).join(name).join("Cargo.toml").is_file())
        .collect();
    names.sort();
    let embedded = folder_names(&root.join(EMBEDDED_MODULES))?;
    let mut modules = Vec::new();
    for package in names
    {
        let mut files = declared_files(root, &package)?;
        let prefix = format!("{package}.");
        files.extend(
            embedded
                .iter()
                .filter(|name| return name.starts_with(&prefix))
                .map(|name| return format!("{EMBEDDED_MODULES}/{name}")),
        );
        if files.is_empty()
        {
            return Err(format!("packages/{package} names no module of {MODULE_CRATES}/{package}"));
        }
        modules.push(PackageModule { package, files: files.into_iter().collect() });
    }
    return Ok(modules);
}

/// The module files the package's own manifests name.
fn declared_files(root: &Path, package: &str) -> Result<BTreeSet<String>, String>
{
    let mut files = BTreeSet::new();
    for (manifest, table) in MANIFESTS
    {
        let path = root.join("packages").join(package).join(manifest);
        if !path.is_file()
        {
            continue;
        }
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        let parsed: toml::Table =
            toml::from_str(&text).map_err(|error| format!("parse {}: {error}", path.display()))?;
        let entries = parsed.get(table).and_then(toml::Value::as_array);
        for entry in entries.into_iter().flatten()
        {
            if let Some(module) = entry.get("module").and_then(toml::Value::as_str)
            {
                files.insert(format!("packages/{package}/{module}"));
            }
        }
    }
    return Ok(files);
}

/// The names in a folder, or none when there is no such folder.
fn folder_names(folder: &Path) -> Result<Vec<String>, String>
{
    if !folder.is_dir()
    {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).map_err(|error| format!("list {}: {error}", folder.display()))?
    {
        let entry = entry.map_err(|error| format!("list {}: {error}", folder.display()))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    return Ok(names);
}
