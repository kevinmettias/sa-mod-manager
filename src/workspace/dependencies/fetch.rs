//! The explicit opt-in dependency download: HTTPS only, hash-verified, landing in its own folder with a provenance record.

use sha2::{Digest, Sha256};
use std::io::Read;
use super::{log_info, Path, PathBuf, AppError, dependency_catalog, safe_name, fs, Duration, state_directory, unix_now};

/// Dependency fetches allow a long download but a short connect.
pub(super) const CONNECT_TIMEOUT_SECS: u64 = 30;

pub(super) const DOWNLOAD_TIMEOUT_SECS: u64 = 600;

pub(super) const BYTES_PER_GIB: u64 = 1024 * 1024 * 1024;

pub(super) const HEX_CHARS_PER_BYTE: usize = 2;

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
        let chunk = buffer.get(..read).ok_or_else(|| AppError::Tool(format!(
            "download reader reported {read} bytes for a {DOWNLOAD_BUFFER_BYTES}-byte buffer"
        )))?;
        total = total.saturating_add(read as u64);
        if total > MAX_DOWNLOAD_BYTES
        {
            drop(out);
            let _ = fs::remove_file(&partial);
            return Err(AppError::Tool(format!(
                "download exceeded the {} GiB fetch limit",
                MAX_DOWNLOAD_BYTES / BYTES_PER_GIB
            )));
        }
        hasher.update(chunk);
        out.write_all(chunk)?;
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

pub(super) const MAX_DOWNLOAD_BYTES: u64 = 4 * 1024 * 1024 * 1024;

pub(super) const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;

/// Where a dependency's fetch lands: a folder of its own, like update
/// archives, so two dependencies released under one file name (`release.zip`)
/// never replace each other's download.
pub(super) fn download_destination(game_root: &Path, url: &str, id: &str) -> PathBuf
{
    let file_name = download_file_name(url, id);
    return state_directory(game_root)
        .join("downloads")
        .join("dependencies")
        .join(safe_name(id))
        .join(file_name);
}

pub(super) fn download_file_name(url: &str, id: &str) -> String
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

pub(super) fn normalize_hash(value: &str) -> String
{
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    return if lower.starts_with("sha256:") {
        lower
    } else {
        format!("sha256:{lower}")
    };
}

pub(super) fn record_fetch(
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
pub(super) struct FetchRecord<'a>
{
    pub(super) id: &'a str,
    pub(super) url: &'a str,
    pub(super) sha256: &'a str,
    pub(super) bytes: u64,
    pub(super) path: &'a Path,
}

pub(super) fn hex_lower(bytes: &[u8]) -> String
{
    let mut out = String::with_capacity(bytes.len().saturating_mul(HEX_CHARS_PER_BYTE));
    for byte in bytes
    {
        out.push_str(&format!("{byte:02x}"));
    }
    return out;
}
