//! The digest that tells whether a package's files changed.

use crate::prelude::*;
use sa_mod_manager_content_identity::{TreeFile, sha256_file, tree_digest};

pub(super) fn package_content_identity(root: &Path) -> Result<String, String>
{
    let mut entries = Vec::new();
    collect_tree_entries(root, root, &mut entries)?;
    return Ok(tree_digest(&mut entries));
}

fn collect_tree_entries(root: &Path, directory: &Path, entries: &mut Vec<TreeFile>) -> Result<(), String>
{
    let listing = fs::read_dir(directory)
        .map_err(|err| format!("read package directory {}: {err}", directory.display()))?;
    for entry in listing
    {
        let entry = entry
            .map_err(|err| format!("read package directory {}: {err}", directory.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|err| format!("inspect {}: {err}", path.display()))?;
        if file_type.is_dir()
        {
            collect_tree_entries(root, &path, entries)?;
            continue;
        }
        if !file_type.is_file()
        {
            return Err(format!(
                "package entry {} is not a regular file or directory",
                path.display()
            ));
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|err| format!("relative path for {}: {err}", path.display()))?;
        let path_text = relative.to_string_lossy().replace('\\', "/");
        let metadata = entry
            .metadata()
            .map_err(|err| format!("metadata {}: {err}", path.display()))?;
        let digest = sha256_file(&path).map_err(|err| format!("hash {}: {err}", path.display()))?;
        entries.push(TreeFile {
            path: path_text,
            size: metadata.len(),
            sha256: digest,
        });
    }
    return Ok(());
}
