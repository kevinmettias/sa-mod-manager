//! Package folders that are literal `modloader` containers: a source collapsed onto the one mod folder it holds, and a container's mod folders.

use super::{PackageReport, PlanPlacement, normalize_path, BTreeSet, file_name, BTreeMap};

/// A ModLoader target carries two extra path parts beyond its source.
pub(super) const LOADER_EXTRA_PARTS: usize = 2;

/// A copy whose payload sits entirely under its own `modloader/<name>/` tree
/// installs that named folder into the loader package; keeping the container
/// would nest a second `modloader/` level. The same applies when the source
/// folder itself is a loader container ("modloader", "to modloader") holding
/// one named folder.
pub(super) fn collapse_folder_loader_source(report: &PackageReport, placement: &PlanPlacement, source: &str) -> String
{
    if !placement.has_folder_loader()
    {
        return source.to_string();
    }
    let source = normalize_path(source);
    let source_parts: Vec<&str> = source.split('/').collect();
    let loader_words = crate::declared_names::loader_component_words();
    let mut child_names: BTreeSet<String> = BTreeSet::new();
    let mut loader_names: BTreeSet<String> = BTreeSet::new();
    let mut loader_folder: Option<String> = None;
    let mut directories: BTreeSet<String> = BTreeSet::new();
    let mut files = 0usize;
    let mut loader_covered = 0usize;
    let mut direct_file = false;
    for entry in report.entries.iter()
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').collect();
        let Some((head, below)) = parts.split_at_checked(source_parts.len()) else
        {
            continue;
        };
        let Some((&child, deeper)) = below.split_first() else
        {
            continue;
        };
        let under_source = head
            .iter()
            .zip(&source_parts)
            .all(|(left, right)| left.eq_ignore_ascii_case(right));
        if !under_source
        {
            continue;
        }
        if entry.is_dir
        {
            directories.insert(child.to_string());
            continue;
        }
        files = files.saturating_add(1);
        if deeper.is_empty()
        {
            direct_file = true;
            continue;
        }
        child_names.insert(child.to_string());
        let loader_segment = crate::declared_names::is_loader_folder_word(child);
        // `modloader/<name>/…`: the loader folder's name and a part beneath it.
        if let (&[name, _, ..], true) = (deeper, loader_segment)
        {
            loader_names.insert(name.to_string());
            loader_folder = Some(child.to_string());
            loader_covered = loader_covered.saturating_add(1);
        }
    }
    if files == 0
    {
        return source;
    }
    if loader_names.len() == 1 && loader_covered == files
    {
        let folder = loader_folder
            .or_else(|| loader_words.first().cloned())
            .unwrap_or_default();
        return format!(
            "{source}/{folder}/{}",
            loader_names.into_iter().next().unwrap_or_default()
        );
    }
    let lower_source = source.to_ascii_lowercase();
    let source_name = file_name(&lower_source);
    // The source's own name, not an ancestor segment: `modloader/My Mod` is
    // content inside the loader tree, not a loader container.
    let exact_word = loader_words.iter().any(|word| source_name == word);
    let named_source = !exact_word
        && loader_words
            .iter()
            .any(|word| source_name.contains(word));
    let single_named_child = named_source && child_names.len() == 1 && !direct_file;
    if single_named_child
    {
        let name = child_names.into_iter().next().unwrap_or_default();
        if directories.contains(&name)
        {
            return format!("{source}/{name}");
        }
    }
    return source;
}

/// The entries directly inside a literal `modloader/` folder of the package.
pub(super) fn loader_folder_children(report: &PackageReport, folder: &str) -> Vec<String>
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    let depth = folder.split('/').count();
    let mut children: BTreeMap<String, String> = BTreeMap::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        if !path.to_ascii_lowercase().starts_with(&prefix)
        {
            continue;
        }
        let child = path.split('/').take(depth.saturating_add(1)).collect::<Vec<_>>().join("/");
        children.entry(child.to_ascii_lowercase()).or_insert(child);
    }
    return children.into_values().collect();
}
