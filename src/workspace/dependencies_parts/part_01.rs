use crate::prelude::*;

/// Dependency fetches allow a long download but a short connect.
const CONNECT_TIMEOUT_SECS: u64 = 30;
const DOWNLOAD_TIMEOUT_SECS: u64 = 600;
const BYTES_PER_GIB: u64 = 1024 * 1024 * 1024;
const HEX_CHARS_PER_BYTE: usize = 2;
use sha2::{Digest, Sha256};
use std::io::Read;

/// A dependency in the catalog: detection rules plus optional fetch source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Dependency
{
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) files: Vec<String>,
    #[serde(default)]
    pub(crate) folders: Vec<String>,
    #[serde(default)]
    pub(crate) optional: bool,
    #[serde(default)]
    pub(crate) required_by: Vec<String>,
    #[serde(default)]
    pub(crate) url: Option<String>,
    #[serde(default)]
    pub(crate) sha256: Option<String>,
    #[serde(default)]
    pub(crate) notes: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DependencyStatus
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) found: bool,
    pub(crate) optional: bool,
    pub(crate) required_by: Vec<String>,
    pub(crate) evidence: Vec<String>,
    pub(crate) has_source: bool,
    pub(crate) notes: String,
}

#[derive(Deserialize)]
struct CatalogFile
{
    #[serde(default)]
    dependencies: Vec<CatalogEntry>,
}

/// The user catalog's on-disk shape: `detect` groups the match rules and
/// `source` groups the fetch URL/hash, so a hand-written catalog reads clearly.
#[derive(Deserialize)]
struct CatalogEntry
{
    id: String,
    name: Option<String>,
    #[serde(default)]
    detect: CatalogDetect,
    #[serde(default)]
    source: CatalogSource,
    optional: Option<bool>,
    #[serde(default)]
    required_by: Vec<String>,
    notes: Option<String>,
}

#[derive(Default, Deserialize)]
struct CatalogDetect
{
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    folders: Vec<String>,
}

#[derive(Default, Deserialize)]
struct CatalogSource
{
    url: Option<String>,
    sha256: Option<String>,
}

/// Built-in detection-only catalog. No URLs are baked in: a source must come
/// from the user catalog (`dependency_catalog`), because guessing download links
/// for third-party mods is not something the manager should do.
pub(crate) fn builtin_dependencies() -> Vec<Dependency>
{
    return vec![
        Dependency {
            id: "cleo-plus".to_string(),
            name: "CLEO+ (SA)".to_string(),
            files: vec!["CLEO.asi".to_string()],
            folders: vec!["CLEO".to_string()],
            optional: false,
            required_by: vec!["most CLEO script mods".to_string()],
            url: None,
            sha256: None,
            notes: "CLEO runtime and its script folder".to_string(),
        },
        Dependency {
            id: "open-limit-adjuster".to_string(),
            name: "Open Limit Adjuster".to_string(),
            files: vec![
                "OpenLimitAdjuster.asi".to_string(),
                "III.VC.SA.LimitAdjuster.asi".to_string(),
                "$fastman92limitAdjuster.asi".to_string(),
            ],
            folders: Vec::new(),
            optional: false,
            required_by: vec!["large texture/model packs (RoSA, HD packs)".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "pedfuncs".to_string(),
            name: "PedFuncs".to_string(),
            files: vec!["PedFuncs.asi".to_string()],
            folders: Vec::new(),
            optional: false,
            required_by: vec!["ESRGAN Original Peds Vary".to_string()],
            url: None,
            sha256: None,
            notes: "Required by upgraded ped models".to_string(),
        },
        Dependency {
            id: "earshot".to_string(),
            name: "EarShot / OpenAL".to_string(),
            files: vec!["EarShot.asi".to_string(), "OpenAL32.dll".to_string()],
            folders: Vec::new(),
            optional: true,
            required_by: vec!["EarShot weapon audio".to_string()],
            url: None,
            sha256: None,
            notes: "Root-level ASI plus OpenAL runtime".to_string(),
        },
        Dependency {
            id: "skygfx".to_string(),
            name: "SkyGfx".to_string(),
            files: vec!["skygfx.asi".to_string()],
            folders: Vec::new(),
            optional: true,
            required_by: vec!["graphics/ENB-style presets".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "essentials".to_string(),
            name: "Essentials pack".to_string(),
            files: Vec::new(),
            folders: vec![
                "modloader/_ESSENTIALS".to_string(),
                "_ESSENTIALS".to_string(),
            ],
            optional: false,
            required_by: vec!["many SA mod sets".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "rosa-evolved".to_string(),
            name: "RoSA Project Evolved".to_string(),
            files: Vec::new(),
            folders: vec!["modloader/RoSA Project Evolved".to_string()],
            optional: true,
            required_by: vec!["RoSA-adapted fixes and textures".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
    ];
}

/// Built-ins merged with the configured user catalog (by id; a user entry
/// replaces detection/source fields it supplies).
pub(crate) fn dependency_catalog() -> Vec<Dependency>
{
    return dependency_catalog_with(crate::settings::configured_dependency_catalog().as_deref());
}

fn dependency_catalog_with(path: Option<&Path>) -> Vec<Dependency>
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
fn override_supplied_fields(existing: &mut Dependency, entry: CatalogEntry)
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

pub(crate) fn collect_dependency_status(game_root: &Path) -> Vec<DependencyStatus>
{
    return dependency_status_from(game_root, dependency_catalog());
}

/// The built-in entries are San Andreas runtimes (CLEO, limit adjusters,
/// `SkyGfx`), so another game is checked against the user catalog's own
/// entries alone. A folder no game is detected in keeps San Andreas, as a
/// plan does.
fn dependency_status_from(game_root: &Path, catalog: Vec<Dependency>) -> Vec<DependencyStatus>
{
    let is_sa = discover_install_at(game_root).is_none_or(|install| install.adapter.has_sa_runtime_mechanics());
    let builtin: BTreeSet<String> = builtin_dependencies().into_iter().map(|dependency| dependency.id).collect();
    let mut statuses = Vec::new();
    for dependency in catalog
    {
        if !is_sa && builtin.contains(&dependency.id)
        {
            continue;
        }
        let mut evidence = Vec::new();
        for file in &dependency.files
        {
            if game_root.join(file).is_file()
            {
                evidence.push(file.clone());
            }
        }
        for folder in &dependency.folders
        {
            if game_root.join(folder).exists()
            {
                evidence.push(folder.clone());
            }
        }
        statuses.push(DependencyStatus {
            id: dependency.id,
            name: dependency.name,
            found: !evidence.is_empty(),
            optional: dependency.optional,
            required_by: dependency.required_by,
            evidence,
            has_source: dependency.url.is_some(),
            notes: dependency.notes,
        });
    }
    statuses.sort_by(|left, right| left.id.cmp(&right.id));
    return statuses;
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

/// Explicit opt-in fetch. `confirmed` must be true (the CLI requires `--yes`);
/// the URL must be HTTPS and the result must match the catalog hash unless the
/// caller passed `allow_unverified` for a catalog entry without a hash.
/// The opt-ins and overrides one dependency fetch runs under.
pub(crate) struct DependencyFetch<'a>
{
    pub(crate) confirmed: bool,
    pub(crate) allow_unverified: bool,
    pub(crate) url_override: Option<&'a str>,
    pub(crate) sha_override: Option<&'a str>,
}
