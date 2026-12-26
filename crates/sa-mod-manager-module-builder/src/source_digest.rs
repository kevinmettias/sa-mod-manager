//! One digest for everything a crate is built from inside this repository.

use sa_mod_manager_content_identity::sha256_bytes;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The digest of a crate's manifest and sources and of every repository crate
/// it depends on. Line endings and test files do not count, since neither
/// changes the build.
///
/// # Errors
/// When a manifest or source cannot be read.
pub fn source_digest(root: &Path, crate_directory: &Path) -> Result<String, String>
{
    let mut waiting = vec![normal(crate_directory)];
    let mut crates = BTreeSet::new();
    while let Some(directory) = waiting.pop()
    {
        if crates.insert(directory.clone())
        {
            waiting.extend(path_dependencies(root, &directory)?);
        }
    }
    let mut listing = String::new();
    for directory in &crates
    {
        let mut files = vec![directory.join("Cargo.toml")];
        collect_sources(root, &directory.join("src"), &mut files)?;
        files.sort();
        for file in files
        {
            let text = fs::read_to_string(root.join(&file))
                .map_err(|error| format!("read {}: {error}", file.display()))?
                .replace("\r\n", "\n");
            let name = file.to_string_lossy().replace('\\', "/");
            listing.push_str(&format!("{name} {}\n", sha256_bytes(text.as_bytes())));
        }
    }
    return Ok(sha256_bytes(listing.as_bytes()));
}

/// The repository crates a manifest depends on.
fn path_dependencies(root: &Path, directory: &Path) -> Result<Vec<PathBuf>, String>
{
    let manifest = root.join(directory).join("Cargo.toml");
    let text = fs::read_to_string(&manifest)
        .map_err(|error| format!("read {}: {error}", manifest.display()))?;
    let parsed: toml::Table =
        toml::from_str(&text).map_err(|error| format!("parse {}: {error}", manifest.display()))?;
    let dependencies = parsed.get("dependencies").and_then(toml::Value::as_table);
    return Ok(dependencies
        .into_iter()
        .flatten()
        .filter_map(|(_, dependency)| return dependency.get("path").and_then(toml::Value::as_str))
        .map(|path| return normal(&directory.join(path)))
        .collect());
}

fn collect_sources(root: &Path, folder: &Path, files: &mut Vec<PathBuf>) -> Result<(), String>
{
    let listed = fs::read_dir(root.join(folder))
        .map_err(|error| format!("list {}: {error}", folder.display()))?;
    for entry in listed
    {
        let entry = entry.map_err(|error| format!("list {}: {error}", folder.display()))?;
        let name = entry.file_name();
        let relative = folder.join(&name);
        if entry.path().is_dir()
        {
            if name != "tests"
            {
                collect_sources(root, &relative, files)?;
            }
            continue;
        }
        let is_source = relative.extension().is_some_and(|extension| return extension == "rs");
        if is_source && name != "tests.rs"
        {
            files.push(relative);
        }
    }
    return Ok(());
}

/// The path without `.` and `..`, so a crate reached two ways is one crate.
fn normal(path: &Path) -> PathBuf
{
    let mut result = PathBuf::new();
    for component in path.components()
    {
        match component
        {
            Component::CurDir => (),
            Component::ParentDir =>
            {
                result.pop();
            }
            _ => result.push(component),
        }
    }
    return result;
}

#[cfg(test)]
mod tests;
