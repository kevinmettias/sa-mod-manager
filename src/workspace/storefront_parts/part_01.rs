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
