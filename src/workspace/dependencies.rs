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

pub(crate) fn fetch_dependency(
    game_root: &Path,
    id: &str,
    fetch: DependencyFetch<'_>,
) -> Result<PathBuf, AppError>
{
    use std::io::Write;
    let DependencyFetch {
        confirmed,
        allow_unverified,
        url_override,
        sha_override,
    } = fetch;
    let Some(dependency) = dependency_catalog().into_iter().find(|item| item.id == safe_name(id))
    else {
        return Err(AppError::Usage(format!(
            "unknown dependency `{id}`; run `deps` to list catalog ids"
        )));
    };
    let url = url_override
        .map(str::to_string)
        .or_else(|| dependency.url.clone());
    let sha256 = sha_override
        .map(str::to_string)
        .or_else(|| dependency.sha256.clone());
    let Some(url) = url else {
        return Err(AppError::Usage(format!(
            "`{}` has no source URL; pass --url <https://...> or add one in the dependency catalog (config `dependency_catalog`)",
            dependency.id
        )));
    };
    if !url.to_ascii_lowercase().starts_with("https://")
    {
        return Err(AppError::Usage(format!(
            "refusing non-HTTPS source for `{}`: {url}",
            dependency.id
        )));
    }
    if sha256.is_none() && !allow_unverified
    {
        return Err(AppError::Usage(format!(
            "`{}` has no SHA-256; pass --sha256 <hex> or --allow-unverified to fetch it anyway",
            dependency.id
        )));
    }
    if !confirmed
    {
        return Err(AppError::Usage(format!(
            "refusing to download {} from {url}; re-run with --yes to confirm (expected sha256: {})",
            dependency.name,
            sha256.as_deref().unwrap_or("not pinned")
        )));
    }

    let final_path = download_destination(game_root, &url, &dependency.id);
    let downloads = final_path.parent().map(Path::to_path_buf).unwrap_or_default();
    fs::create_dir_all(&downloads)?;
    let file_name = final_path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    let partial = downloads.join(format!(".{file_name}.part"));

    log_info!("downloading {} from {url}", dependency.name);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        // GitHub release links redirect across hosts; following them is expected,
        // but never accept the bytes over plain HTTP.
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .call()
        .map_err(|err| AppError::Tool(format!("download {url} failed: {err}")))?;
    let final_url = response.get_url().to_string();
    if !final_url.to_ascii_lowercase().starts_with("https://")
    {
        return Err(AppError::Tool(format!(
            "download for `{}` ended at a non-HTTPS URL ({final_url}); refusing",
            dependency.id
        )));
    }
    let expected_bytes = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(bytes) = expected_bytes
        && bytes > MAX_DOWNLOAD_BYTES
    {
        return Err(AppError::Tool(format!(
            "download is {bytes} bytes, past the {} GiB fetch limit",
            MAX_DOWNLOAD_BYTES / BYTES_PER_GIB
        )));
    }

    let mut reader = response.into_reader();
    let mut out = fs::File::create(&partial)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; DOWNLOAD_BUFFER_BYTES];
    let mut total: u64 = 0;
    // unbounded-loop: allow: the loop stops at EOF and the byte cap is enforced inside
    loop
    {
        let read = reader.read(&mut buffer)?;
        if read == 0
        {
            break;
        }
        total += read as u64;
        if total > MAX_DOWNLOAD_BYTES
        {
            drop(out);
            let _ = fs::remove_file(&partial);
            return Err(AppError::Tool(format!(
                "download exceeded the {} GiB fetch limit",
                MAX_DOWNLOAD_BYTES / BYTES_PER_GIB
            )));
        }
        hasher.update(&buffer[..read]);
        out.write_all(&buffer[..read])?;
    }
    out.sync_all()?;
    drop(out);

    let actual = format!("sha256:{}", hex_lower(&hasher.finalize()));
    if let Some(expected) = &sha256
    {
        let expected = normalize_hash(expected);
        if !actual.eq_ignore_ascii_case(&expected)
        {
            let _ = fs::remove_file(&partial);
            return Err(AppError::Tool(format!(
                "hash mismatch for {}: expected {expected}, got {actual}; download discarded",
                dependency.id
            )));
        }
    }

    if final_path.exists()
    {
        fs::remove_file(&final_path)?;
    }
    fs::rename(&partial, &final_path)?;
    record_fetch(
        game_root,
        FetchRecord {
            id: &dependency.id,
            url: &url,
            sha256: &actual,
            bytes: total,
            path: &final_path,
        },
    )?;
    println!("fetched: {}", final_path.display());
    println!("sha256 : {actual}");
    return Ok(final_path);
}

const MAX_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;

/// Where a dependency's fetch lands: a folder of its own, like update
/// archives, so two dependencies released under one file name (`release.zip`)
/// never replace each other's download.
fn download_destination(game_root: &Path, url: &str, id: &str) -> PathBuf
{
    let file_name = download_file_name(url, id);
    return state_directory(game_root)
        .join("downloads")
        .join("dependencies")
        .join(safe_name(id))
        .join(file_name);
}

fn download_file_name(url: &str, id: &str) -> String
{
    let base = url.split(['?', '#']).next().unwrap_or(url);
    let candidate = base.rsplit('/').next().unwrap_or("");
    // `safe_name` never returns an empty name, so a URL naming no file is
    // recognised before it is normalized.
    if candidate.trim_matches(['.', ' ']).is_empty()
    {
        return format!("{}.download", safe_name(id));
    }
    return safe_name(candidate);
}

fn normalize_hash(value: &str) -> String
{
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    return if lower.starts_with("sha256:") {
        lower
    } else {
        format!("sha256:{lower}")
    };
}

fn record_fetch(
    game_root: &Path,
    record: FetchRecord<'_>,
) -> Result<(), AppError>
{
    let FetchRecord {
        id,
        url,
        sha256,
        bytes,
        path,
    } = record;
    let provenance = state_directory(game_root).join("provenance");
    fs::create_dir_all(&provenance)?;
    let record = serde_json::json!({
        "version": 1,
        "dependency": id,
        "url": url,
        "sha256": sha256,
        "bytes": bytes,
        "path": path.display().to_string(),
        "fetched_unix": unix_now(),
    });
    let text = serde_json::to_string(&record)
        .map_err(|err| AppError::Tool(format!("serialize fetch record: {err}")))?;
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(provenance.join("fetch.jsonl"))?;
    writeln!(file, "{text}")?;
    return Ok(());
}

/// A fetched dependency's provenance record.
struct FetchRecord<'a>
{
    id: &'a str,
    url: &'a str,
    sha256: &'a str,
    bytes: u64,
    path: &'a Path,
}

fn hex_lower(bytes: &[u8]) -> String
{
    let mut out = String::with_capacity(bytes.len() * HEX_CHARS_PER_BYTE);
    for byte in bytes
    {
        out.push_str(&format!("{byte:02x}"));
    }
    return out;
}


#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn two_dependencies_never_download_to_one_file()
    {
        // Every fetch landed in one downloads/ folder under the URL's last
        // segment, so two dependencies released as `release.zip` (or whose
        // URLs end in `/`) shared one file: fetching the second replaced the
        // first, and the path printed for the first now held the second.
        let root = Path::new("C:/game");
        let cleo = download_destination(root, "https://example.org/cleo/releases/release.zip", "cleo");
        let loader = download_destination(root, "https://example.org/loader/releases/release.zip?x=1", "modloader");
        assert_ne!(cleo, loader, "each dependency has its own file");
        assert!(cleo.ends_with("release.zip"), "the file keeps its released name: {}", cleo.display());
        let bare = download_destination(root, "https://example.org/get/", "pedfuncs");
        assert_ne!(bare, download_destination(root, "https://example.org/other/", "silentpatch"));
        assert!(
            bare.file_name().is_some_and(|name| name.to_string_lossy().contains("pedfuncs")),
            "a URL naming no file falls back to the dependency's id: {}",
            bare.display()
        );
    }

    #[test]
    fn builtin_catalog_ids_are_unique_and_detection_only()
    {
        let catalog = builtin_dependencies();
        let mut ids: Vec<&str> = catalog.iter().map(|item| item.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), catalog.len());
        assert!(catalog.iter().all(|item| item.url.is_none()));
        assert!(catalog.iter().any(|item| item.id == "pedfuncs"));
    }

    #[test]
    fn status_detects_root_files_and_folders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deps-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("CLEO")).expect("create fixture");
        fs::write(root.join("PedFuncs.asi"), b"x").expect("write fixture");
        let statuses = collect_dependency_status(&root);
        let by_id = |id: &str| {
            statuses
                .iter()
                .find(|status| status.id == id)
                .expect("catalog id is listed")
        };
        assert!(by_id("pedfuncs").found);
        assert!(by_id("cleo-plus").found);
        assert!(!by_id("skygfx").found);
        assert!(!by_id("pedfuncs").has_source);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn user_catalog_merges_by_id_and_supplies_source()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-depcatalog-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("dependencies.json");
        fs::write(
            &path,
            r#"{"version":1,"dependencies":[{"id":"pedfuncs","name":"PedFuncs","detect":{"files":["PedFuncs.asi"],"folders":[]},"source":{"url":"https://example.invalid/pedfuncs.zip","sha256":"abc"},"required_by":["custom"]}]}"#,
        )
        .expect("write fixture");
        let catalog = dependency_catalog_with(Some(&path));
        let pedfuncs = catalog
            .iter()
            .find(|item| item.id == "pedfuncs")
            .expect("pedfuncs is listed");
        assert_eq!(pedfuncs.url.as_deref(), Some("https://example.invalid/pedfuncs.zip"));
        assert_eq!(pedfuncs.sha256.as_deref(), Some("abc"));
        assert_eq!(pedfuncs.required_by, vec!["custom".to_string()]);
        // An unlisted builtin remains untouched.
        assert!(catalog.iter().any(|item| item.id == "cleo-plus"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn a_user_entry_that_adds_a_source_keeps_the_builtin_detection()
    {
        // A user catalog entry is meant to replace the fields it supplies.
        // One that only added a fetch source replaced the whole entry: the
        // dependency lost its detection files, so a mod requiring it stayed
        // blocked after it was installed, and an optional one became
        // required.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-depcatalog-source-only-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("dependencies.json");
        fs::write(
            &path,
            r#"{"version":1,"dependencies":[{"id":"pedfuncs","source":{"url":"https://example.invalid/pedfuncs.zip"}},{"id":"earshot","source":{"url":"https://example.invalid/earshot.zip"}}]}"#,
        )
        .expect("write fixture");
        let builtins = builtin_dependencies();

        let catalog = dependency_catalog_with(Some(&path));

        for id in a_user_entry_that_adds_a_source_keeps_the_builtin_detection_cases()
        {
            let builtin = builtins.iter().find(|item| item.id == id).expect("a built-in entry");
            let merged = catalog
                .iter()
                .find(|item| item.id == id)
                .fixture("the catalog lists every built-in dependency");
            assert_eq!(merged.files, builtin.files, "{id} keeps its detection files");
            assert_eq!(merged.folders, builtin.folders, "{id} keeps its detection folders");
            assert_eq!(merged.optional, builtin.optional, "{id} keeps whether it is optional");
            assert_eq!(merged.name, builtin.name, "{id} keeps its name");
            assert!(merged.url.is_some(), "{id} gains the source");
        }
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `a_user_entry_that_adds_a_source_keeps_the_builtin_detection`, declared apart from the logic that reads them.
    fn a_user_entry_that_adds_a_source_keeps_the_builtin_detection_cases() -> Vec<&'static str>
    {
        return vec!["pedfuncs", "earshot"];
    }
    #[test]
    fn catalog_template_lists_detection_entries_with_empty_sources()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deptemplate-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("dependencies.json");
        write_catalog_template(&path).expect("template writes");
        let value: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&path).expect("read template"),
        )
        .expect("template is valid json");
        let entries = value
            .get("dependencies")
            .and_then(serde_json::Value::as_array)
            .expect("dependencies array");
        assert_eq!(entries.len(), builtin_dependencies().len());
        assert!(entries.iter().all(|entry| {
            entry
                .get("source")
                .and_then(|source| source.get("url"))
                .map(serde_json::Value::is_null)
                .unwrap_or(false)
        }));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn fetch_refuses_unsafe_inputs_before_any_network_access()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-fetchguard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");

        let non_https = fetch_dependency(&root, "pedfuncs", DependencyFetch {
        confirmed: true,
        allow_unverified: false,
        url_override: Some("http://x/y.zip"),
        sha_override: None,
    })
            .expect_err("http refused")
            .to_string();
        assert!(non_https.contains("non-HTTPS"));

        let unpinned = fetch_dependency(&root, "pedfuncs", DependencyFetch {
        confirmed: true,
        allow_unverified: false,
        url_override: Some("https://example.invalid/y.zip"),
        sha_override: None,
    })
        .expect_err("unpinned refused")
        .to_string();
        assert!(unpinned.contains("--sha256"));

        let unconfirmed = fetch_dependency(&root, "pedfuncs", DependencyFetch {
        confirmed: false,
        allow_unverified: true,
        url_override: Some("https://example.invalid/y.zip"),
        sha_override: None,
    })
        .expect_err("unconfirmed refused")
        .to_string();
        assert!(unconfirmed.contains("--yes"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn hash_normalization_accepts_bare_and_prefixed()
    {
        assert_eq!(normalize_hash("ABCD"), "sha256:abcd");
        assert_eq!(normalize_hash("sha256:ABCD"), "sha256:abcd");
    }
}
#[cfg(test)]
mod game_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn the_san_andreas_catalog_is_not_checked_against_another_game()
    {
        // The built-in catalog lists San Andreas runtimes (CLEO+, Open Limit
        // Adjuster, SkyGfx...). `deps` and the compatibility rules checked it
        // against every game, so a GTA V install was told it was missing
        // CLEO+ and RoSA. The UI already shows the catalog for San Andreas
        // only. An entry of the user's own catalog still applies to any game.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deps-other-game-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").fixture("write exe");
        let mut catalog = builtin_dependencies();
        catalog.push(Dependency {
            id: "shvdn".to_string(),
            name: "ScriptHookVDotNet".to_string(),
            files: vec!["ScriptHookVDotNet.asi".to_string()],
            folders: Vec::new(),
            optional: false,
            required_by: Vec::new(),
            url: None,
            sha256: None,
            notes: String::new(),
        });

        let statuses = dependency_status_from(&root, catalog);

        let ids: Vec<&str> = statuses.iter().map(|status| status.id.as_str()).collect();
        assert_eq!(ids, vec!["shvdn"], "only the user's entry applies to GTA V");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
