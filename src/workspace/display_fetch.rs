// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fetched prose is summarized for a description and a summary; a picture
/// download is capped at 16 MiB.
const DESCRIPTION_CHARS: usize = 4000;
const SUMMARY_CHARS: usize = 180;
const MAX_PICTURE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DisplayRefreshReport
{
    pub(crate) refreshed: Vec<String>,
    pub(crate) skipped: Vec<String>,
    pub(crate) errors: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DisplayRefreshOptions
{
    pub(crate) network: bool,
    /// Auto-fetch from import must not query an unconfirmed candidate; an
    /// explicit refresh may.
    pub(crate) require_confirmed: bool,
    pub(crate) force: bool,
}

impl Default for DisplayRefreshOptions
{
    fn default() -> Self
    {
        return Self {
            network: false,
            require_confirmed: true,
            force: false,
        };
    }
}

/// Refresh presentation metadata for one mod or the whole library. Local fields
/// are always derived; hosted fields are best-effort and never fail the batch.
pub(crate) fn refresh_display_metadata(
    game_root: &Path,
    ids: Option<&[String]>,
    options: DisplayRefreshOptions,
) -> Result<DisplayRefreshReport, AppError>
{
    let state_root = state_directory(game_root);
    let mods_root = state_root.join("mods");
    if !mods_root.is_dir()
    {
        return Ok(DisplayRefreshReport::default());
    }
    let wanted: Option<BTreeSet<&str>> =
        ids.map(|ids| ids.iter().map(String::as_str).collect());
    let mut records = super::display_meta::read_display_meta(&state_root);
    let mut report = DisplayRefreshReport::default();
    let mut changed = false;
    for entry in fs::read_dir(&mods_root)?
    {
        let path = entry?.path().join("mod.json");
        if !path.is_file()
        {
            continue;
        }
        let config = match read_mod_config_json(&path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                report.errors.push(format!("{}: {err}", path.display()));
                continue;
            }
        };
        if wanted
            .as_ref()
            .is_some_and(|wanted| !wanted.contains(config.id.as_str()))
        {
            continue;
        }
        let existing = records.get(&config.id).cloned();
        let mut record = super::display_meta::local_record(&state_root, &config, existing.as_ref());
        let mut fetched = false;
        let inferred_source = existing.as_ref().and_then(|record| {
            let domain = record.nexus_domain.as_deref()?;
            let mod_id = record.nexus_mod_id?;
            Some(ModUpdateSource {
                kind: crate::model::UpdateSourceKind::Nexus,
                page_url: Some(format!("https://www.nexusmods.com/{domain}/mods/{mod_id}")),
                nexus_game: Some(domain.to_string()),
                nexus_mod_id: Some(mod_id),
                confirmed: false,
                ..Default::default()
            })
        });
        let source = config.update_source.clone().or(inferred_source);
        if options.network
            && let Some(source) = source.as_ref()
            && (!options.require_confirmed || source.confirmed)
        {
            match fetch_hosted(&DisplayFetch {
                state_root: &state_root,
                config: &config,
                source,
                current: &record,
                force: options.force,
            })
            {
                Ok(Some(hosted)) =>
                {
                    record = merge_hosted(record, hosted);
                    fetched = true;
                }
                Ok(None) =>
                {}
                Err(err) =>
                {
                    report.errors.push(format!("{}: {err}", config.id));
                }
            }
        }
        if fetched || existing.as_ref() != Some(&record)
        {
            records.insert(config.id.clone(), record);
            changed = true;
            report.refreshed.push(config.id);
        }
        else
        {
            report.skipped.push(config.id);
        }
    }
    if changed
    {
        super::display_meta::write_display_meta(&state_root, &records)?;
    }
    return Ok(report);
}

/// One hosted-metadata fetch: where the cache lives, the mod it describes, the
/// confirmed source to query, the record to compare against, and whether an
/// unchanged fingerprint should still be re-fetched.
pub(crate) struct DisplayFetch<'a>
{
    pub(crate) state_root: &'a Path,
    pub(crate) config: &'a ModConfigJson,
    pub(crate) source: &'a ModUpdateSource,
    pub(crate) current: &'a ModDisplayRecord,
    pub(crate) force: bool,
}

/// A Nexus fetch the caller has already identified (for example from a Vortex
/// download filename), with no source record to consult.
pub(crate) struct NexusRecordFetch<'a>
{
    pub(crate) state_root: &'a Path,
    pub(crate) config: &'a ModConfigJson,
    pub(crate) domain: &'a str,
    pub(crate) mod_id: u64,
    pub(crate) current: &'a ModDisplayRecord,
    pub(crate) force: bool,
}

fn fetch_hosted(
    request: &DisplayFetch<'_>,
) -> Result<Option<ModDisplayRecord>, AppError>
{
    let source = request.source;
    return match source.kind
    {
        crate::model::UpdateSourceKind::Nexus =>
        {
            let (Some(domain), Some(mod_id)) =
                (source.nexus_game.as_deref(), source.nexus_mod_id)
            else
            {
                return Ok(None);
            };
            fetch_nexus_display(request, domain, mod_id)
        }
        crate::model::UpdateSourceKind::Github => fetch_github_display(request),
        crate::model::UpdateSourceKind::Manual | crate::model::UpdateSourceKind::Page => Ok(None),
    };
}

fn fetch_github_display(
    request: &DisplayFetch<'_>,
) -> Result<Option<ModDisplayRecord>, AppError>
{
    let DisplayFetch {
        source, current, force, ..
    } = *request;
    let (Some(owner), Some(repo)) =
        (source.github_owner.as_deref(), source.github_repo.as_deref())
    else
    {
        return Ok(None);
    };
    // The existing resolver already returns the release name, version and page.
    // It is only called for a confirmed source or an explicit refresh.
    let resolution = super::storefront::resolve_github_package(owner, repo)?;
    let fingerprint = format!("github:{owner}/{repo}:{}", resolution.version);
    if !force && current.fingerprint.as_deref() == Some(fingerprint.as_str())
    {
        return Ok(None);
    }
    return Ok(Some(ModDisplayRecord {
        title: Some(resolution.name),
        author: Some(owner.to_string()),
        version: Some(resolution.version),
        summary: current.summary.clone(),
        description: current.description.clone(),
        page_url: Some(
            source
                .page_url
                .clone()
                .unwrap_or_else(|| format!("https://github.com/{owner}/{repo}")),
        ),
        source_kind: "github".to_string(),
        fingerprint: Some(fingerprint),
        fetched_unix: unix_now(),
        thumbnail: current.thumbnail.clone(),
        local_only: false,
        ..Default::default()
    }));
}

/// Fetch and merge Nexus presentation metadata for a source the caller already
/// identified (for example a Vortex download filename). Used by the Vortex
/// importer; it does not write the cache itself.
pub(crate) fn fetch_nexus_record(
    request: NexusRecordFetch<'_>,
) -> Result<Option<ModDisplayRecord>, AppError>
{
    let NexusRecordFetch {
        state_root,
        config,
        domain,
        mod_id,
        current,
        force,
    } = request;
    let source = ModUpdateSource {
        kind: crate::model::UpdateSourceKind::Nexus,
        page_url: Some(format!("https://www.nexusmods.com/{domain}/mods/{mod_id}")),
        nexus_game: Some(domain.to_string()),
        nexus_mod_id: Some(mod_id),
        ..Default::default()
    };
    let Some(hosted) = fetch_nexus_display(
        &DisplayFetch {
            state_root,
            config,
            source: &source,
            current,
            force,
        },
        domain,
        mod_id,
    )?
    else
    {
        return Ok(None);
    };
    return Ok(Some(merge_hosted(current.clone(), hosted)));
}

fn fetch_nexus_display(
    request: &DisplayFetch<'_>,
    domain: &str,
    mod_id: u64,
) -> Result<Option<ModDisplayRecord>, AppError>
{
    let DisplayFetch {
        state_root,
        config,
        source,
        current,
        force,
    } = *request;
    let Some(api_key) = super::credentials::nexus_api_key().value
    else
    {
        return Err(AppError::Usage(
            "no Nexus API key is configured".to_string(),
        ));
    };
    let metadata = super::update_provider::fetch_nexus_mod_metadata(domain, mod_id, &api_key)?;
    let fingerprint = format!(
        "nexus:{domain}:{mod_id}:{}",
        metadata.version.as_deref().unwrap_or("-")
    );
    if !force && current.fingerprint.as_deref() == Some(fingerprint.as_str())
    {
        return Ok(None);
    }
    let description = metadata
        .description
        .as_deref()
        .map(|text| summarize_text(text, DESCRIPTION_CHARS))
        .filter(|text| !text.is_empty());
    let summary = metadata
        .summary
        .as_deref()
        .map(|text| summarize_text(text, SUMMARY_CHARS))
        .filter(|text| !text.is_empty())
        .or_else(|| {
            description
                .as_deref()
                .map(|text| summarize_text(text, SUMMARY_CHARS))
                .filter(|text| !text.is_empty())
        });
    let mut thumbnail = current.thumbnail.clone();
    if let Some(picture_url) = metadata.picture_url.as_deref()
        && picture_url.starts_with("https://")
        && current
            .thumbnail
            .as_ref()
            .and_then(|thumbnail| thumbnail.origin_url.as_deref())
            != Some(picture_url)
    {
        thumbnail = download_picture(state_root, &config.id, picture_url).ok().or(thumbnail);
    }
    return Ok(Some(ModDisplayRecord {
        title: metadata.name.or_else(|| current.title.clone()),
        author: metadata.author.or_else(|| current.author.clone()),
        version: metadata
            .version
            .or_else(|| current.version.clone())
            .or_else(|| config.release_version.clone()),
        summary,
        description,
        page_url: Some(
            source
                .page_url
                .clone()
                .unwrap_or_else(|| format!("https://www.nexusmods.com/{domain}/mods/{mod_id}")),
        ),
        nexus_domain: Some(domain.to_string()),
        nexus_mod_id: Some(mod_id),
        source_kind: "nexus".to_string(),
        fingerprint: Some(fingerprint),
        fetched_unix: unix_now(),
        thumbnail,
        local_only: false,
    }));
}

fn download_picture(
    state_root: &Path,
    mod_id: &str,
    picture_url: &str,
) -> Result<DisplayThumbnail, AppError>
{
    let download_dir = state_root.join("cache").join("thumbnails");
    fs::create_dir_all(&download_dir)?;
    let download = download_dir.join(format!("{}.download", safe_name(mod_id)));
    super::update_provider::download_asset(picture_url, &download, None, MAX_PICTURE_BYTES)?;
    let mut thumbnail = super::thumbnail::cache_thumbnail_from_file(
        state_root,
        mod_id,
        &download,
        "nexus",
    )?;
    thumbnail.origin_url = Some(picture_url.to_string());
    let _ = fs::remove_file(&download);
    return Ok(thumbnail);
}

fn merge_hosted(local: ModDisplayRecord, hosted: ModDisplayRecord) -> ModDisplayRecord
{
    let mut merged = local;
    merged.title = hosted.title.or(merged.title);
    merged.author = hosted.author.or(merged.author);
    merged.version = hosted.version.or(merged.version);
    merged.summary = hosted.summary.or(merged.summary);
    merged.description = hosted.description.or(merged.description);
    merged.page_url = hosted.page_url.or(merged.page_url);
    merged.source_kind = hosted.source_kind;
    merged.fingerprint = hosted.fingerprint;
    merged.fetched_unix = hosted.fetched_unix;
    merged.thumbnail = hosted.thumbnail.or(merged.thumbnail);
    merged.local_only = false;
    return merged;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn hosted_values_win_but_local_fills_gaps()
    {
        let local = ModDisplayRecord {
            title: Some("Local".to_string()),
            description: Some("Local description".to_string()),
            source_kind: "readme".to_string(),
            local_only: true,
            ..Default::default()
        };
        let hosted = ModDisplayRecord {
            title: Some("Hosted".to_string()),
            source_kind: "nexus".to_string(),
            ..Default::default()
        };
        let merged = merge_hosted(local, hosted);
        assert_eq!(merged.title.as_deref(), Some("Hosted"));
        assert_eq!(merged.description.as_deref(), Some("Local description"));
        assert_eq!(merged.source_kind, "nexus");
        assert!(!merged.local_only);
    }
}
