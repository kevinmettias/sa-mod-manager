//! Package discovery over a local source directory.
//!
//! The update system answers "is an installed package newer?". This module
//! answers "what packages are available here?" for a folder of archives or
//! extracted packages, using the same analysis and refusals as import. It is a
//! provider-neutral starting point: a network provider can return the same
//! entries later without changing the review surface.
use crate::prelude::*;

/// A search asks for at most this many results.
const MAX_SEARCH_RESULTS: usize = 50;
const SEARCH_TIMEOUT_SECS: u64 = 30;
/// A catalog download may take ten minutes.
const CATALOG_DOWNLOAD_TIMEOUT_SECS: u64 = 60 * 10;
const COPY_BUFFER_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontEntry
{
    pub(crate) path: String,
    /// `installable`, `needs-review` or `refused`.
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) package_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) package_identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<String>,
    pub(crate) already_imported: bool,
    pub(crate) operations: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontReport
{
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) query: Option<String>,
    pub(crate) entries: Vec<StorefrontEntry>,
    pub(crate) installable: usize,
    pub(crate) refused: usize,
}

/// Browse a directory of candidate packages. Hidden entries are skipped; files
/// and directories are both treated as package sources. Nothing is extracted,
/// imported or changed.
pub(crate) fn browse_package_source(
    game_root: &Path,
    source: &Path,
    query: Option<&str>,
) -> Result<StorefrontReport, AppError>
{
    let query = query
        .map(str::trim)
        .filter(|query| !query.is_empty())
        .map(str::to_ascii_lowercase);
    if !source.is_dir()
    {
        return Err(AppError::Usage(format!(
            "package source is not a directory: {}",
            source.display()
        )));
    }
    let mut candidates = Vec::new();
    for entry in fs::read_dir(source)?.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
        {
            continue;
        }
        candidates.push(entry.path());
    }
    candidates.sort();
    let mut entries = Vec::new();
    for candidate in candidates
    {
        match super::import::preview_import_operation(
            &candidate,
            game_root,
            super::import::OptionSelection::DeclaredOnly,
            None,
        )
        {
            Ok(preview) =>
            {
                let already_imported =
                    inspect_imported_mod(game_root, &preview.package_id)
                        .ok()
                        .flatten()
                        .is_some();
                let needs_review = !preview.warnings.is_empty()
                    || !preview.skipped_options.is_empty();
                entries.push(StorefrontEntry {
                    path: candidate.display().to_string(),
                    status: if needs_review
                    {
                        "needs-review".to_string()
                    }
                    else
                    {
                        "installable".to_string()
                    },
                    package_id: Some(preview.package_id),
                    package_identity: Some(preview.package_identity),
                    display_name: preview.display_name,
                    version: preview.version,
                    dependencies: preview.dependencies,
                    already_imported,
                    operations: preview.operations.len(),
                    warnings: preview.warnings,
                    error: None,
                });
            }
            Err(err) =>
            {
                entries.push(StorefrontEntry {
                    path: candidate.display().to_string(),
                    status: "refused".to_string(),
                    package_id: None,
                    package_identity: None,
                    display_name: None,
                    version: None,
                    dependencies: Vec::new(),
                    already_imported: false,
                    operations: 0,
                    warnings: Vec::new(),
                    error: Some(format!("{err}")),
                });
            }
        }
    }
    if let Some(query) = &query
    {
        entries.retain(|entry| is_entry_match(entry, query));
    }
    let installable = entries
        .iter()
        .filter(|entry| entry.status == "installable")
        .count();
    let refused = entries
        .iter()
        .filter(|entry| entry.status == "refused")
        .count();
    return Ok(StorefrontReport {
        source: source.display().to_string(),
        query,
        entries,
        installable,
        refused,
    });
}

fn is_entry_match(entry: &StorefrontEntry, query: &str) -> bool
{
    let mut haystack = vec![entry.path.to_ascii_lowercase()];
    for value in [
        entry.package_id.as_deref(),
        entry.display_name.as_deref(),
        entry.version.as_deref(),
        entry.error.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        haystack.push(value.to_ascii_lowercase());
    }
    haystack.extend(
        entry
            .dependencies
            .iter()
            .map(|dependency| dependency.to_ascii_lowercase()),
    );
    return haystack.iter().any(|value| value.contains(query));
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontInstallReport
{
    pub(crate) package_id: String,
    pub(crate) path: String,
    pub(crate) imported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    pub(crate) profile_added: bool,
}

/// Install one discovered package and optionally add it to a profile. The
/// package must still be present in the source and match the identity the
/// catalog reported; import uses the same engine and the run lock.
pub(crate) fn install_storefront_package(
    game_root: &Path,
    source: &Path,
    package_id: &str,
    profile: Option<&str>,
) -> Result<StorefrontInstallReport, AppError>
{
    let report = browse_package_source(game_root, source, Some(package_id))?;
    let matching: Vec<&StorefrontEntry> = report
        .entries
        .iter()
        .filter(|entry| {
            entry.package_id.as_deref() == Some(package_id)
                && entry.status != "refused"
        })
        .collect();
    let entry = match matching.as_slice()
    {
        [entry] => *entry,
        [] =>
        {
            return Err(AppError::Usage(format!(
                "package `{package_id}` is not an installable entry in {}",
                source.display()
            )));
        }
        several =>
        {
            return Err(AppError::Usage(format!(
                "package id `{package_id}` names {} entries in {} ({}); import the one you mean with `import <path>`",
                several.len(),
                source.display(),
                several.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>().join(", ")
            )));
        }
    };
    let options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: profile.unwrap_or("default").to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let _run_lock = acquire_run_lock(game_root)?;
    // The entry's id is the one the import derives from its path, not one the
    // user chose for it: import without an override, so an unrelated package
    // that derives an existing mod's id is refused rather than replacing it.
    super::import::import_package_with_options_as(
        super::import::ImportRequest {
            package: Path::new(&entry.path),
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: None,
        },
    )?;
    let mut profile_added = false;
    if let Some(profile) = profile
    {
        let config = state_directory(game_root)
            .join("mods")
            .join(safe_name(package_id))
            .join("mod.json");
        if !config.is_file()
        {
            return Err(AppError::Tool(format!(
                "imported package `{package_id}` has no mod config at {}",
                config.display()
            )));
        }
        add_mod_to_profile_json(game_root, profile, &config)?;
        profile_added = true;
    }
    return Ok(StorefrontInstallReport {
        package_id: package_id.to_string(),
        path: entry.path.clone(),
        imported: true,
        profile: profile.map(str::to_string),
        profile_added,
    });
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExternalPackageEntry
{
    pub(crate) provider: String,
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    pub(crate) stars: u64,
    pub(crate) downloads: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) license: Option<String>,
}

/// Search GitHub repositories as external package candidates. Results are not
/// installable until a release asset is reviewed; the provider label and URL
/// make that distinction explicit. HTTPS only; no personal data is sent.
pub(crate) fn search_github_packages(
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalPackageEntry>, AppError>
{
    let query = query.trim();
    if query.is_empty()
    {
        return Err(AppError::Usage(
            "storefront search needs a non-empty query".to_string(),
        ));
    }
    let limit = limit.clamp(1, MAX_SEARCH_RESULTS);
    let url = format!(
        "https://api.github.com/search/repositories?q={}&per_page={limit}&sort=stars&order=desc",
        percent_encode(query)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, response) =>
            {
                let reset = response
                    .header("X-RateLimit-Remaining")
                    .filter(|remaining| *remaining == "0")
                    .and_then(|_| response.header("X-RateLimit-Reset"))
                    .map(|reset| format!(" (rate limited until unix {reset})"))
                    .unwrap_or_default();
                AppError::Usage(format!("GitHub search returned {code}{reset}"))
            }
            ureq::Error::Transport(transport) =>
            {
                AppError::Tool(format!("GitHub search failed: {transport}"))
            }
        })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "GitHub search redirected away from HTTPS".to_string(),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("GitHub search response unreadable: {err}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("GitHub search response is not JSON: {err}")))?;
    return Ok(parse_github_search(&value, limit));
}

fn parse_github_search(
    value: &serde_json::Value,
    limit: usize,
) -> Vec<ExternalPackageEntry>
{
    let Some(items) = value.get("items").and_then(serde_json::Value::as_array)
    else
    {
        return Vec::new();
    };
    return items
        .iter()
        .filter_map(|item| {
            let full_name = item.get("full_name")?.as_str()?.to_string();
            let url = item.get("html_url")?.as_str()?.to_string();
            if !url.starts_with("https://")
            {
                return None;
            }
            Some(ExternalPackageEntry {
                provider: "github".to_string(),
                name: full_name,
                description: item
                    .get("description")
                    .and_then(serde_json::Value::as_str)
                    .filter(|description| !description.trim().is_empty())
                    .map(str::to_string),
                url,
                version: None,
                author: None,
                stars: item
                    .get("stargazers_count")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                downloads: 0,
                updated_at: item
                    .get("updated_at")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                license: item
                    .get("license")
                    .and_then(|license| license.get("spdx_id"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
            })
        })
        .take(limit)
        .collect();
}

fn percent_encode(value: &str) -> String
{
    let mut encoded = String::new();
    for byte in value.as_bytes()
    {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~')
        {
            encoded.push(*byte as char);
        }
        else
        {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    return encoded;
}

/// Search Nexus Mods for a game domain. Requires the configured API key; the
/// key is sent only in the `apikey` header and never logged.
pub(crate) fn search_nexus_packages(
    domain: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalPackageEntry>, AppError>
{
    let domain = domain.trim().to_ascii_lowercase();
    let query = query.trim();
    if domain.is_empty() || query.is_empty()
    {
        return Err(AppError::Usage(
            "Nexus search needs a game domain and a non-empty query".to_string(),
        ));
    }
    let Some(api_key) = super::credentials::nexus_api_key().value
    else
    {
        return Err(AppError::Usage(
            "Nexus search needs an API key; store one with `config nexus-key set` or the environment".to_string(),
        ));
    };
    let limit = limit.clamp(1, MAX_SEARCH_RESULTS);
    let url = format!(
        "https://api.nexusmods.com/v1/games/{domain}/mods/search.json?search={}&page=1",
        percent_encode(query)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .set("apikey", &api_key)
        .set("Accept", "application/json")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, response) =>
            {
                let limit = response
                    .header("X-RL-Remaining")
                    .filter(|remaining| *remaining == "0")
                    .and_then(|_| response.header("X-RL-Reset"))
                    .map(|reset| format!(" (rate limited until unix {reset})"))
                    .unwrap_or_default();
                AppError::Usage(format!("Nexus search returned {code}{limit}"))
            }
            ureq::Error::Transport(transport) =>
            {
                AppError::Tool(format!("Nexus search failed: {transport}"))
            }
        })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "Nexus search redirected away from HTTPS".to_string(),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("Nexus response unreadable: {err}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("Nexus response is not JSON: {err}")))?;
    return Ok(parse_nexus_search(&value, &domain, limit));
}

fn parse_nexus_search(
    value: &serde_json::Value,
    domain: &str,
    limit: usize,
) -> Vec<ExternalPackageEntry>
{
    let items = value
        .as_array()
        .or_else(|| value.get("mods").and_then(serde_json::Value::as_array));
    let Some(items) = items
    else
    {
        return Vec::new();
    };
    return items
        .iter()
        .filter_map(|item| {
            let mod_id = item.get("mod_id").and_then(serde_json::Value::as_u64)?;
            let name = item.get("name")?.as_str()?.to_string();
            let text = |field: &str| {
                item.get(field)
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
            };
            Some(ExternalPackageEntry {
                provider: "nexus".to_string(),
                name,
                description: text("summary").or_else(|| text("description")),
                url: format!("https://www.nexusmods.com/{domain}/mods/{mod_id}"),
                version: text("version"),
                author: text("author"),
                stars: 0,
                downloads: item
                    .get("downloads")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                updated_at: text("updated_time").or_else(|| text("uploaded_time")),
                license: None,
            })
        })
        .take(limit)
        .collect();
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontAsset
{
    pub(crate) name: String,
    pub(crate) url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontResolution
{
    pub(crate) provider: String,
    pub(crate) name: String,
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) download_url: Option<String>,
    /// The provider requires a page handoff (for example a free Nexus account).
    pub(crate) manual: bool,
    pub(crate) assets: Vec<StorefrontAsset>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Resolve a GitHub repository to its latest release assets. This is still an
/// external candidate: a selected asset must be downloaded, reviewed and
/// imported through the normal analysis path.
pub(crate) fn resolve_github_package(
    owner: &str,
    repo: &str,
) -> Result<StorefrontResolution, AppError>
{
    let release = super::update_provider::fetch_github_release(owner, repo)?;
    let page_url = release
        .page_url
        .clone()
        .or_else(|| Some(format!("https://github.com/{owner}/{repo}/releases")));
    let assets = release
        .assets
        .iter()
        .map(|asset| StorefrontAsset {
            name: asset.name.clone(),
            url: asset.url.clone(),
            size: asset.size,
            sha256: asset.sha256.clone(),
        })
        .collect::<Vec<_>>();
    return Ok(StorefrontResolution {
        provider: "github".to_string(),
        name: release
            .name
            .clone()
            .unwrap_or_else(|| format!("{owner}/{repo}")),
        version: release.tag,
        page_url,
        download_url: None,
        manual: false,
        assets,
        notes: if release.prerelease
        {
            vec!["latest release is marked prerelease".to_string()]
        }
        else
        {
            Vec::new()
        },
    });
}

/// Resolve a Nexus mod to its main file. Free accounts yield `manual = true`
/// and no download URL; the user opens the page and imports the archive.
pub(crate) fn resolve_nexus_package(
    domain: &str,
    mod_id: u64,
) -> Result<StorefrontResolution, AppError>
{
    let Some(api_key) = super::credentials::nexus_api_key().value
    else
    {
        return Err(AppError::Usage(
            "Nexus resolution needs an API key; store one with `config nexus-key set` or the environment".to_string(),
        ));
    };
    let release = super::update_provider::fetch_nexus_release(domain, mod_id, &api_key)?;
    let assets = release
        .file
        .as_ref()
        .map(|file| {
            vec![StorefrontAsset {
                name: file.name.clone(),
                url: format!(
                    "https://www.nexusmods.com/{domain}/mods/{mod_id}?tab=files&file_id={}",
                    file.file_id
                ),
                size: file.size,
                sha256: None,
            }]
        })
        .unwrap_or_default();
    let mut notes = Vec::new();
    if release.manual
    {
        notes.push(
            "the account has no direct download link; open the page and import the archive"
                .to_string(),
        );
    }
    return Ok(StorefrontResolution {
        provider: "nexus".to_string(),
        name: release
            .name
            .clone()
            .unwrap_or_else(|| format!("{domain}/{mod_id}")),
        version: release.version,
        page_url: Some(release.page_url),
        download_url: release.download_url,
        manual: release.manual,
        assets,
        notes,
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontFetchReport
{
    pub(crate) provider: String,
    pub(crate) asset: String,
    pub(crate) output: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) verified: Option<bool>,
}

fn selected_asset(
    assets: &[StorefrontAsset],
    name: Option<&str>,
) -> Result<StorefrontAsset, AppError>
{
    if let Some(name) = name
    {
        return assets
            .iter()
            .find(|asset| asset.name.eq_ignore_ascii_case(name))
            .cloned()
            .ok_or_else(|| {
                AppError::Usage(format!("release has no asset named `{name}`"))
            });
    }
    return match assets
    {
        [asset] => Ok(asset.clone()),
        [] => Err(AppError::Usage(
            "release has no downloadable assets".to_string(),
        )),
        _ =>
        {
            Err(AppError::Usage(
                "release has multiple assets; pass --asset <name>".to_string(),
            ))
        }
    };
}

const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024 * 1024;
fn download_to_file(
    url: &str,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    output: &Path,
) -> Result<(u64, String, Option<bool>), AppError>
{
    use sha2::Digest;
    use std::io::Read;
    use std::io::Write;
    if !url.starts_with("https://")
    {
        return Err(AppError::Usage(format!(
            "refusing a non-HTTPS package URL: {url}"
        )));
    }
    if output.exists()
    {
        return Err(AppError::Usage(format!(
            "download output already exists: {}",
            output.display()
        )));
    }
    let parent = output.parent().ok_or_else(|| {
        AppError::Usage(format!(
            "download output has no parent directory: {}",
            output.display()
        ))
    })?;
    fs::create_dir_all(parent)?;
    let name = output
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("package");
    let temporary = output.with_file_name(format!(
        ".{name}.download-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(CATALOG_DOWNLOAD_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let result = (|| -> Result<(u64, String), AppError> {
        let response = agent.get(url).call().map_err(|err| match err
        {
            ureq::Error::Status(code, _) =>
            {
                AppError::Usage(format!("package download returned {code}"))
            }
            ureq::Error::Transport(transport) =>
            {
                AppError::Tool(format!("package download failed: {transport}"))
            }
        })?;
        if !response.get_url().starts_with("https://")
        {
            return Err(AppError::Usage(
                "package download redirected away from HTTPS".to_string(),
            ));
        }
        let limit = expected_size.unwrap_or(MAX_DOWNLOAD_BYTES).min(MAX_DOWNLOAD_BYTES);
        if let Some(length) = response
            .header("Content-Length")
            .and_then(|length| length.parse::<u64>().ok())
            && length > limit
        {
            return Err(AppError::Usage(format!(
                "package download declares {length} bytes, above the {limit}-byte bound"
            )));
        }
        let mut reader = response.into_reader();
        let file = fs::File::create(&temporary)?;
        let mut writer = std::io::BufWriter::new(file);
        let mut hasher = sha2::Sha256::new();
        let mut bytes = 0u64;
        let mut buffer = vec![0u8; COPY_BUFFER_BYTES];
        loop
        {
            let read = reader
                .read(&mut buffer)
                .map_err(|err| AppError::Tool(format!("package download read failed: {err}")))?;
            if read == 0
            {
                break;
            }
            hasher.update(&buffer[..read]);
            writer.write_all(&buffer[..read])?;
            bytes += read as u64;
            if bytes > limit
            {
                return Err(AppError::Usage(format!(
                    "package download exceeded the {limit}-byte bound"
                )));
            }
        }
        writer.flush()?;
        writer.get_ref().sync_all()?;
        return Ok((bytes, format!("sha256:{}", hex_lower(&hasher.finalize()))));
    })();
    let (bytes, sha256) = match result
    {
        Ok(value) => value,
        Err(err) =>
        {
            let _ = fs::remove_file(&temporary);
            return Err(err);
        }
    };
    let expected_sha = expected_sha256.map(|sha| {
        sha.trim()
            .strip_prefix("sha256:")
            .unwrap_or(sha.trim())
            .to_ascii_lowercase()
    });
    let actual_hex = sha256
        .strip_prefix("sha256:")
        .unwrap_or(&sha256)
        .to_ascii_lowercase();
    let size_mismatch = expected_size.is_some_and(|expected| expected != bytes);
    let hash_mismatch = expected_sha
        .as_deref()
        .is_some_and(|expected| expected != actual_hex);
    if size_mismatch || hash_mismatch
    {
        let _ = fs::remove_file(&temporary);
        return Err(AppError::Usage(format!(
            "downloaded package failed verification (size {bytes}, {sha256})"
        )));
    }
    if output.exists()
    {
        let _ = fs::remove_file(&temporary);
        return Err(AppError::Usage(format!(
            "download output appeared while downloading: {}",
            output.display()
        )));
    }
    fs::rename(&temporary, output)?;
    let had_evidence = expected_sha.is_some() || expected_size.is_some();
    return Ok((bytes, sha256, had_evidence.then_some(true)));
}

fn hex_lower(bytes: &[u8]) -> String
{
    return bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
}

/// Fetch a resolved GitHub asset after explicit selection. The artifact is
/// still untrusted input: import/review is a separate step.
pub(crate) fn fetch_github_asset(
    owner: &str,
    repo: &str,
    asset_name: Option<&str>,
    output: &Path,
) -> Result<StorefrontFetchReport, AppError>
{
    let resolution = resolve_github_package(owner, repo)?;
    let asset = selected_asset(&resolution.assets, asset_name)?;
    let (bytes, sha256, verified) = download_to_file(
        &asset.url,
        asset.size,
        asset.sha256.as_deref(),
        output,
    )?;
    return Ok(StorefrontFetchReport {
        provider: "github".to_string(),
        asset: asset.name,
        output: output.display().to_string(),
        bytes,
        sha256,
        verified,
    });
}

/// Fetch a resolved Nexus main file when the account has a direct link. A free
/// account has no direct link; the caller is told to use the page handoff.
pub(crate) fn fetch_nexus_asset(
    domain: &str,
    mod_id: u64,
    output: &Path,
) -> Result<StorefrontFetchReport, AppError>
{
    let resolution = resolve_nexus_package(domain, mod_id)?;
    let Some(url) = resolution.download_url.as_deref()
    else
    {
        return Err(AppError::Usage(
            "Nexus did not provide a direct download link; open the mod page and import the archive"
                .to_string(),
        ));
    };
    let asset = resolution
        .assets
        .first()
        .cloned()
        .ok_or_else(|| AppError::Usage("Nexus release has no main file".to_string()))?;
    let (bytes, sha256, verified) =
        download_to_file(url, asset.size, None, output)?;
    return Ok(StorefrontFetchReport {
        provider: "nexus".to_string(),
        asset: asset.name,
        output: output.display().to_string(),
        bytes,
        sha256,
        verified,
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontAcquireReport
{
    pub(crate) fetch: StorefrontFetchReport,
    pub(crate) operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) authorization_digest: Option<String>,
    pub(crate) record: String,
}

pub(crate) fn acquire_github_package(
    request: GithubAcquire<'_>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let GithubAcquire {
        game_root,
        owner,
        repo,
        asset_name,
        output,
        as_id,
    } = request;
    let fetch = fetch_github_asset(owner, repo, asset_name, output)?;
    return proposal_for_fetched(game_root, fetch, as_id);
}

/// Fetch a GitHub asset and immediately create a typed import proposal. The
/// download is still unverified as a package until import analysis runs; the
/// proposal records that analysis and requires explicit authorization.
/// A GitHub asset to fetch and propose as an import.
pub(crate) struct GithubAcquire<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) owner: &'a str,
    pub(crate) repo: &'a str,
    pub(crate) asset_name: Option<&'a str>,
    pub(crate) output: &'a Path,
    pub(crate) as_id: Option<&'a str>,
}

pub(crate) fn acquire_nexus_package(
    request: NexusAcquire<'_>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let NexusAcquire {
        game_root,
        domain,
        mod_id,
        output,
        as_id,
    } = request;
    let fetch = fetch_nexus_asset(domain, mod_id, output)?;
    return proposal_for_fetched(game_root, fetch, as_id);
}

/// Fetch a Nexus main file and immediately create a typed import proposal.
/// A Nexus main file to fetch and propose as an import.
pub(crate) struct NexusAcquire<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) domain: &'a str,
    pub(crate) mod_id: u64,
    pub(crate) output: &'a Path,
    pub(crate) as_id: Option<&'a str>,
}

pub(crate) fn read_storefront_catalog(
    game_root: &Path,
) -> Result<StorefrontCatalog, AppError>
{
    let path = catalog_path(game_root);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES)
    else
    {
        return Ok(StorefrontCatalog {
            version: 1,
            updated_unix: 0,
            entries: Vec::new(),
        });
    };
    let mut catalog: StorefrontCatalog = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid storefront catalog: {err}")))?;
    if catalog.version == 0
    {
        catalog.version = 1;
    }
    return Ok(catalog);
}

/// Persisted catalog of external discoveries, merged by provider and URL.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct StorefrontCatalog
{
    pub(crate) version: u32,
    pub(crate) updated_unix: u64,
    pub(crate) entries: Vec<ExternalPackageEntry>,
}

/// Merge external results into the catalog. The key is provider plus URL; a
/// later observation refreshes the descriptive fields rather than duplicating
/// the entry.
pub(crate) fn save_external_catalog(
    game_root: &Path,
    entries: &[ExternalPackageEntry],
) -> Result<StorefrontCatalog, AppError>
{
    let mut catalog = read_storefront_catalog(game_root)?;
    for entry in entries
    {
        if let Some(existing) = catalog.entries.iter_mut().find(|existing| {
            existing.provider == entry.provider && existing.url == entry.url
        })
        {
            *existing = entry.clone();
        }
        else
        {
            catalog.entries.push(entry.clone());
        }
    }
    catalog.entries.sort_by(|left, right| {
        right
            .stars
            .cmp(&left.stars)
            .then_with(|| right.downloads.cmp(&left.downloads))
            .then_with(|| left.name.cmp(&right.name))
    });
    catalog.version = 1;
    catalog.updated_unix = unix_now();
    let path = catalog_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&catalog)
        .map_err(|err| AppError::Tool(format!("serialize storefront catalog: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(catalog);
}

fn proposal_for_fetched(
    game_root: &Path,
    fetch: StorefrontFetchReport,
    as_id: Option<&str>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let report = super::operation::propose_import_operation(
        game_root,
        Path::new(&fetch.output),
        as_id,
        super::import::OptionSelection::DeclaredOnly,
    )?;
    let authorization_digest = report
        .operation
        .proposal
        .as_ref()
        .map(|proposal| proposal.authorization_digest.clone());
    return Ok(StorefrontAcquireReport {
        fetch,
        operation: report.operation.id,
        authorization_digest,
        record: report.path,
    });
}

fn catalog_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("storefront")
        .join("catalog.json");
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the storefront response under judgment is what these name.
    const SAMPLE_STARS: u64 = 5;
    const SAMPLE_NEW_STARS: u64 = 6;
    const SAMPLE_SIZE: u64 = 10;
    const SAMPLE_NEXUS_MOD_ID: u64 = 2474;
    const SAMPLE_DOWNLOADS: u64 = 123456;
    const SAMPLE_SEARCH_LIMIT: usize = 10;
    const SAMPLE_GITHUB_STARS: u64 = 42;
    const SAMPLE_LARGER_STARS: u64 = 999;
    const SAMPLE_ENTRY_COUNT: usize = 2;

    #[test]
    fn persists_and_merges_external_catalog_entries()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-catalog-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let entry = ExternalPackageEntry {
            provider: "github".to_string(),
            name: "example/mod".to_string(),
            description: Some("mod".to_string()),
            url: "https://github.com/example/mod".to_string(),
            version: None,
            author: None,
            stars: SAMPLE_STARS,
            downloads: 0,
            updated_at: None,
            license: Some("MIT".to_string()),
        };
        save_external_catalog(&root, std::slice::from_ref(&entry)).fixture("save");
        let mut changed = entry.clone();
        changed.stars = SAMPLE_NEW_STARS;
        save_external_catalog(&root, &[changed]).fixture("merge");
        let catalog = read_storefront_catalog(&root).fixture("read");
        assert_eq!(catalog.entries.len(), 1);
        assert_eq!(catalog.entries[0].stars, SAMPLE_NEW_STARS);
        assert_eq!(catalog.entries[0].license.as_deref(), Some("MIT"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn selects_one_release_asset_or_requires_a_name()
    {
        let one = [StorefrontAsset {
            name: "mod.zip".to_string(),
            url: "https://example.invalid/mod.zip".to_string(),
            size: Some(SAMPLE_SIZE),
            sha256: None,
        }];
        assert_eq!(
            selected_asset(&one, None).fixture("only asset").name,
            "mod.zip"
        );
        let many = [
            one[0].clone(),
            StorefrontAsset {
                name: "source.tar.gz".to_string(),
                url: "https://example.invalid/source.tar.gz".to_string(),
                size: None,
                sha256: None,
            },
        ];
        assert!(selected_asset(&many, None).is_err());
        assert_eq!(
            selected_asset(&many, Some("SOURCE.TAR.GZ"))
                .fixture("named asset")
                .name,
            "source.tar.gz"
        );
    }

    #[test]
    fn parses_nexus_search_results()
    {
        let value = serde_json::json!([
            {
                "mod_id": SAMPLE_NEXUS_MOD_ID,
                "name": "Mod Loader",
                "summary": "Load mods without replacing files",
                "version": "0.3.7",
                "author": "Link2012",
                "downloads": SAMPLE_DOWNLOADS,
                "updated_time": "2026-12-01T00:00:00Z"
            }
        ]);
        let entries = parse_nexus_search(&value, "gtasanandreas", SAMPLE_SEARCH_LIMIT);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].provider, "nexus");
        assert_eq!(entries[0].version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(entries[0].downloads, SAMPLE_DOWNLOADS);
        assert!(
            entries[0]
                .url
                .starts_with("https://www.nexusmods.com/gtasanandreas/mods/2474")
        );
    }

    #[test]
    fn parses_external_repository_search_results()
    {
        let value = serde_json::json!({
            "items": [
                {
                    "full_name": "example/mod",
                    "description": "a mod repository",
                    "html_url": "https://github.com/example/mod",
                    "stargazers_count": SAMPLE_GITHUB_STARS,
                    "updated_at": "2026-12-01T00:00:00Z",
                    "license": {"spdx_id": "MIT"}
                },
                {
                    "full_name": "unsafe/http",
                    "html_url": "http://example.invalid/mod",
                    "stargazers_count": SAMPLE_LARGER_STARS
                }
            ]
        });
        let entries = parse_github_search(&value, SAMPLE_SEARCH_LIMIT);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "example/mod");
        assert_eq!(entries[0].stars, SAMPLE_GITHUB_STARS);
        assert_eq!(entries[0].license.as_deref(), Some("MIT"));
        assert!(entries[0].url.starts_with("https://"));
    }

    #[test]
    fn browses_a_local_package_source_without_importing()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-storefront-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let source = root.join("source");
        let package = source.join("demo");
        fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .fixture("payload");
        fs::write(source.join("README.txt"), b"not a package").fixture("readme");

        let report = browse_package_source(&game_root, &source, None).fixture("browse");
        assert_eq!(report.entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(report.installable, 1);
        assert_eq!(report.refused, 1);
        let demo = report
            .entries
            .iter()
            .find(|entry| entry.package_id.as_deref() == Some("demo"))
            .fixture("demo");
        assert_eq!(demo.status, "installable");
        assert!(!demo.already_imported);
        assert!(demo.operations > 0);
        assert!(report.entries.iter().any(|entry| entry.status == "refused"));
        let filtered =
            browse_package_source(&game_root, &source, Some("DEMO")).fixture("query");
        assert_eq!(filtered.entries.len(), 1);
        assert_eq!(filtered.query.as_deref(), Some("demo"));
        assert!(
            fs::read_dir(state_directory(&game_root).join("library"))
                .map(|entries| entries.count())
                .unwrap_or(0)
                == 0,
            "browsing must not import anything"
        );
        let installed =
            install_storefront_package(&game_root, &source, "demo", Some("p"))
                .fixture("install");
        assert!(installed.imported && installed.profile_added);
        let profile = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("p.json"),
        )
        .fixture("profile");
        assert!(
            profile
                .mods
                .iter()
                .any(|entry| entry.id == "demo"),
            "the package is added to the requested profile"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_storefront_install_never_takes_over_an_unrelated_mods_id()
    {
        // HD.Weapons and HD.Vehicles both derive the id `hd`. A plain import of
        // HD.Vehicles is refused because `hd` belongs to another package, but
        // the storefront passed the id as if the user had chosen it, which
        // skips that check: HD.Vehicles silently replaced HD.Weapons in the
        // library and in every profile using it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-storefront-takeover-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let write_package = |folder: &Path, file: &str| {
            fs::create_dir_all(folder.join("modloader").join("hd")).fixture("package");
            fs::write(folder.join("modloader").join("hd").join(file), b"x").fixture("payload");
        };
        let weapons = root.join("downloads").join("HD.Weapons");
        write_package(&weapons, "weapon.dff");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        super::super::import::import_package_with_options(
            &weapons,
            &options,
            super::super::import::OptionSelection::DeclaredOnly,
            super::super::import::RootRefresh::Keep,
        )
        .fixture("import HD.Weapons");
        let source = root.join("source");
        write_package(&source.join("HD.Vehicles"), "car.dff");

        let result = install_storefront_package(&game_root, &source, "hd", None);

        assert!(result.is_err(), "the unrelated package is refused");
        let library = state_directory(&game_root).join("library").join("hd").join("source");
        assert!(
            library.join("modloader").join("hd").join("weapon.dff").is_file(),
            "the library keeps HD.Weapons"
        );
        assert!(!library.join("modloader").join("hd").join("car.dff").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
