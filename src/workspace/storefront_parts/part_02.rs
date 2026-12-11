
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

fn download_to_file(
    url: &str,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    output: &Path,
) -> Result<(u64, String, Option<bool>), AppError>
{
    const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024 * 1024;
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
        use sha2::Digest;
        let mut reader = response.into_reader();
        let file = fs::File::create(&temporary)?;
        let mut writer = std::io::BufWriter::new(file);
        let mut hasher = sha2::Sha256::new();
        let mut bytes = 0u64;
        let mut buffer = vec![0u8; COPY_BUFFER_BYTES];
        loop
        {
            use std::io::Read;
            let read = reader
                .read(&mut buffer)
                .map_err(|err| AppError::Tool(format!("package download read failed: {err}")))?;
            if read == 0
            {
                break;
            }
            hasher.update(&buffer[..read]);
            use std::io::Write;
            writer.write_all(&buffer[..read])?;
            bytes += read as u64;
            if bytes > limit
            {
                return Err(AppError::Usage(format!(
                    "package download exceeded the {limit}-byte bound"
                )));
            }
        }
        use std::io::Write;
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
