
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
