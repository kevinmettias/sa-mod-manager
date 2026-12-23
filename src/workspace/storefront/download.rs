//! Selecting a release asset and downloading it over HTTPS with size and hash verification.

use super::{Serialize, StorefrontAsset, AppError, Path, fs, OsStr, unix_now, SEARCH_TIMEOUT_SECS, resolve_github_package, resolve_nexus_package};

/// A catalog download may take ten minutes.
pub(super) const CATALOG_DOWNLOAD_TIMEOUT_SECS: u64 = 60 * 10;

pub(super) const COPY_BUFFER_BYTES: usize = 1024 * 1024;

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

// multi-match-resolution: storefront asset selection
pub(super) fn selected_asset(
    assets: &[StorefrontAsset],
    name: Option<&str>,
) -> Result<StorefrontAsset, AppError>
{
    if let Some(name) = name
    {
        let matches: Vec<&StorefrontAsset> = assets
            .iter()
            .filter(|asset| return asset.name.eq_ignore_ascii_case(name))
            .collect();
        if matches.len() > 1
        {
            return Err(AppError::Usage(format!(
                "release has more than one asset named `{name}`"
            )));
        }
        return matches.first().map(|asset| return (*asset).clone()).ok_or_else(|| {
            return AppError::Usage(format!("release has no asset named `{name}`"));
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

pub(super) const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024 * 1024;

pub(super) fn download_to_file(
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
            let chunk = buffer.get(..read).ok_or_else(|| AppError::Tool(format!(
                "package download reader reported {read} bytes for a {COPY_BUFFER_BYTES}-byte buffer"
            )))?;
            hasher.update(chunk);
            writer.write_all(chunk)?;
            bytes = bytes.saturating_add(read as u64);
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

pub(super) fn hex_lower(bytes: &[u8]) -> String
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
