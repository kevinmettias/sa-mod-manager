//! `discovery.toml`: how to recognize a game folder.

use super::{
    KnownFields, LoadedPackage, optional_string_list, parse_known_fields, string_list,
    validate_discovery_name,
};
use crate::prelude::*;

/// The validated contents of one loaded package.
/// How a package's game is recognized on disk: executable names relative to
/// the game root (or a nested root folder below a wrapper), as declared by the
/// `discovery` capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscoverySpec
{
    pub(crate) executables: Vec<String>,
    pub(crate) nested_roots: Vec<String>,
    /// Loader/proxy file names the game loads from its root; a package copy
    /// never overwrites one and process detection knows the executable names.
    pub(crate) loaders: Vec<String>,
    /// Folder markers that must also exist at the matched game root.
    pub(crate) directories: Vec<String>,
}

impl DiscoverySpec
{
    /// The actual game root and executable name when `root` (or one of its
    /// declared nested roots) contains a declared executable.
    pub(crate) fn matched_install(&self, root: &Path) -> Option<(PathBuf, String)>
    {
        for executable in &self.executables
        {
            if root.join(executable).is_file() && self.has_directory_markers(root)
            {
                return Some((root.to_path_buf(), executable.clone()));
            }
            for nested in &self.nested_roots
            {
                let nested_root = root.join(nested);
                if nested_root.join(executable).is_file() && self.has_directory_markers(&nested_root)
                {
                    return Some((nested_root, executable.clone()));
                }
            }
        }
        return None;
    }

    fn has_directory_markers(&self, root: &Path) -> bool
    {
        return self
            .directories
            .iter()
            .all(|directory| root.join(directory).is_dir());
    }
}

pub(super) fn merge_discovery_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.discovery.is_some();
    for dependency in dependencies
    {
        let Some(discovery) = &dependency.discovery else
        {
            continue;
        };
        let target = resolved.discovery.get_or_insert_with(|| DiscoverySpec {
            executables: Vec::new(),
            nested_roots: Vec::new(),
            loaders: Vec::new(),
            directories: Vec::new(),
        });
        for executable in &discovery.executables
        {
            if !target.executables.contains(executable)
            {
                target.executables.push(executable.clone());
            }
        }
        for nested in &discovery.nested_roots
        {
            if !target.nested_roots.contains(nested)
            {
                target.nested_roots.push(nested.clone());
            }
        }
        for loader in &discovery.loaders
        {
            if !target.loaders.contains(loader)
            {
                target.loaders.push(loader.clone());
            }
        }
        for directory in &discovery.directories
        {
            if !target.directories.contains(directory)
            {
                target.directories.push(directory.clone());
            }
        }
    }
    if !declared
        && resolved.discovery.as_ref().is_some_and(|discovery| {
            discovery.executables.is_empty()
                && discovery.nested_roots.is_empty()
                && discovery.loaders.is_empty()
                && discovery.directories.is_empty()
        })
    {
        resolved.discovery = None;
    }
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["discovery"]),
    ("discovery", &["executables", "nested_roots", "loaders", "directories"]),
];

pub(super) fn parse_discovery_spec(path: &Path) -> Result<DiscoverySpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("discovery").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [discovery] table", path.display()));
    };
    let executables = string_list(table, "executables")?;
    for executable in &executables
    {
        validate_discovery_name("executable", executable)?;
    }
    let nested_roots = optional_string_list(table, "nested_roots")?;
    for nested in &nested_roots
    {
        validate_discovery_name("nested root", nested)?;
    }
    let loaders = optional_string_list(table, "loaders")?;
    for loader in &loaders
    {
        validate_discovery_name("loader", loader)?;
    }
    if executables.is_empty() && loaders.is_empty()
    {
        return Err(
            "discovery must name at least one executable or loader".to_string(),
        );
    }
    let directories = optional_string_list(table, "directories")?;
    for directory in &directories
    {
        validate_discovery_name("directory marker", directory)?;
    }
    return Ok(DiscoverySpec {
        executables,
        nested_roots,
        loaders,
        directories,
    });
}
