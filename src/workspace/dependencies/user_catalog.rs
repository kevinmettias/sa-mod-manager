//! The user's dependency catalog file: its on-disk schema, its merge over the built-ins by id, and the starter template.

use super::{Deserialize, log_warn, Dependency, Path, builtin_dependencies, read_capped, MAX_CONTROL_FILE_BYTES, safe_name, AppError, fs};

#[derive(Deserialize)]
pub(super) struct CatalogFile
{
    #[serde(default)]
    pub(super) dependencies: Vec<CatalogEntry>,
}

/// The user catalog's on-disk shape: `detect` groups the match rules and
/// `source` groups the fetch URL/hash, so a hand-written catalog reads clearly.
#[derive(Deserialize)]
pub(super) struct CatalogEntry
{
    pub(super) id: String,
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) detect: CatalogDetect,
    #[serde(default)]
    pub(super) source: CatalogSource,
    pub(super) optional: Option<bool>,
    #[serde(default)]
    pub(super) required_by: Vec<String>,
    pub(super) notes: Option<String>,
}

#[derive(Default, Deserialize)]
pub(super) struct CatalogDetect
{
    #[serde(default)]
    pub(super) files: Vec<String>,
    #[serde(default)]
    pub(super) folders: Vec<String>,
}

#[derive(Default, Deserialize)]
pub(super) struct CatalogSource
{
    pub(super) url: Option<String>,
    pub(super) sha256: Option<String>,
}

/// Built-ins merged with the configured user catalog (by id; a user entry
/// replaces detection/source fields it supplies).
pub(crate) fn dependency_catalog() -> Vec<Dependency>
{
    return dependency_catalog_with(crate::settings::configured_dependency_catalog().as_deref());
}

pub(super) fn dependency_catalog_with(path: Option<&Path>) -> Vec<Dependency>
{
    let mut catalog = builtin_dependencies();
    let Some(path) = path else {
        return catalog;
    };
    let Ok(text) = read_capped(path, MAX_CONTROL_FILE_BYTES) else {
        log_warn!("dependency catalog `{}` could not be read", path.display());
        return catalog;
    };
    let Ok(file) = serde_json::from_str::<CatalogFile>(&text) else {
        log_warn!("dependency catalog `{}` is not valid JSON", path.display());
        return catalog;
    };
    let mut seen_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in &file.dependencies
    {
        let id = safe_name(&entry.id);
        if !seen_ids.insert(id.clone())
        {
            log_warn!(
                "dependency catalog `{}` declares `{id}` more than once; ignoring the catalog",
                path.display()
            );
            return catalog;
        }
    }
    for entry in file.dependencies
    {
        let id = safe_name(&entry.id);
        if let Some(existing) = catalog.iter_mut().find(|item| item.id == id)
        {
            // A user entry for a built-in changes only the fields it
            // supplies: one that adds a fetch source keeps the detection the
            // run and preflight rely on, and whether it is optional.
            override_supplied_fields(existing, entry);
            continue;
        }
        catalog.push(Dependency {
            id: id.clone(),
            name: entry.name.unwrap_or_else(|| id.clone()),
            files: entry.detect.files,
            folders: entry.detect.folders,
            optional: entry.optional.unwrap_or(false),
            required_by: entry.required_by,
            url: entry.source.url,
            sha256: entry.source.sha256,
            notes: entry.notes.unwrap_or_default(),
        });
    }
    return catalog;
}

/// Apply the fields a user catalog entry supplies to a built-in dependency.
/// Detection is replaced only when the entry names files or folders to look
/// for, so an entry without `detect` cannot leave a dependency undetectable.
pub(super) fn override_supplied_fields(existing: &mut Dependency, entry: CatalogEntry)
{
    if let Some(name) = entry.name
    {
        existing.name = name;
    }
    if !entry.detect.files.is_empty() || !entry.detect.folders.is_empty()
    {
        existing.files = entry.detect.files;
        existing.folders = entry.detect.folders;
    }
    if let Some(optional) = entry.optional
    {
        existing.optional = optional;
    }
    if !entry.required_by.is_empty()
    {
        existing.required_by = entry.required_by;
    }
    if entry.source.url.is_some()
    {
        existing.url = entry.source.url;
    }
    if entry.source.sha256.is_some()
    {
        existing.sha256 = entry.source.sha256;
    }
    if let Some(notes) = entry.notes
    {
        existing.notes = notes;
    }
}

/// Write a starter catalog with every built-in detection entry and an empty
/// `source`, so a user can fill in a URL/hash without hand-writing the schema.
pub(crate) fn write_catalog_template(path: &Path) -> Result<(), AppError>
{
    let dependencies: Vec<serde_json::Value> = builtin_dependencies()
        .into_iter()
        .map(|dependency| {
            serde_json::json!({
                "id": dependency.id,
                "name": dependency.name,
                "detect": {
                    "files": dependency.files,
                    "folders": dependency.folders,
                },
                "source": {
                    "url": null,
                    "sha256": null,
                },
                "optional": dependency.optional,
                "required_by": dependency.required_by,
                "notes": dependency.notes,
            })
        })
        .collect();
    let document = serde_json::json!({
        "version": 1,
        "dependencies": dependencies,
    });
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize dependency catalog: {err}")))?;
    fs::write(path, format!("{text}\n"))?;
    return Ok(());
}
