//! Walks the imported mods, applies the filter, scope and policy, resolves each confirmed source and records the classified results.

use super::{log_debug, Path, BTreeSet, UpdateCheckReport, AppError, ensure_state, unix_now, state_directory, PathBuf, fs, read_mod_config_json, forget_cached_result, resolve_manual_source, resolve_github_source, resolve_nexus_source, resolve_page_source, SourceLookup, installed_release_version, resolved_scheme, scheme_label, version_relation, VersionRelation, VersionScheme, UpdateCheckItem, status_label, DownloadInfo, write_cache, write_cache_index};

pub(super) fn check_updates_internal(
    game_root: &Path,
    only: Option<&str>,
    members: Option<&BTreeSet<String>>,
) -> Result<UpdateCheckReport, AppError>
{
    ensure_state(game_root)?;
    let checked_unix = unix_now();
    let mods_root = state_directory(game_root).join("mods");
    let mut configs: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&mods_root)
    {
        for entry in entries.flatten()
        {
            let path = entry.path().join("mod.json");
            if path.is_file()
            {
                configs.push((entry.file_name().to_string_lossy().to_string(), path));
            }
        }
    }
    configs.sort_by(|left, right| left.0.cmp(&right.0));

    let mut report = UpdateCheckReport {
        version: 1,
        checked_unix,
        items: Vec::new(),
        skipped: Vec::new(),
        errors: Vec::new(),
    };
    let mut found_requested = only.is_none();
    for (dir_id, path) in configs
    {
        let config = match read_mod_config_json(&path)
        {
            Ok(config) => config,
            Err(err) => {
                report.errors.push(format!("{dir_id}: {err}"));
                continue;
            }
        };
        if let Some(only) = only
            && config.id != only
            && dir_id != only
        {
            continue;
        }
        if let Some(members) = members
            && !members.contains(&config.id)
        {
            continue;
        }
        found_requested = true;
        if let Some(policy) = config.update_policy.as_ref()
        {
            if !policy.include_dependencies
            {
                log_debug!(
                    "update checks for {} exclude dependencies by policy",
                    config.id
                );
            }
            if policy.allow_prerelease
            {
                log_debug!(
                    "update checks for {} allow prereleases by policy",
                    config.id
                );
            }
            if policy.mode.eq_ignore_ascii_case("pinned") || policy.mode.eq_ignore_ascii_case("ignored")
            {
                report
                    .skipped
                    .push(format!("{}: updates are pinned/ignored", config.id));
                forget_cached_result(game_root, &config.id);
                continue;
            }
        }
        let Some(source) = config.update_source.as_ref() else {
            report
                .skipped
                .push(format!("{}: no update source", config.id));
            forget_cached_result(game_root, &config.id);
            continue;
        };
        if !source.confirmed
        {
            report
                .skipped
                .push(format!("{}: update source not confirmed", config.id));
            forget_cached_result(game_root, &config.id);
            continue;
        }
        if super::super::update_provider::provider_descriptor(&source.kind).is_none()
        {
            report.skipped.push(format!(
                "{}: unsupported update provider `{}`",
                config.id, source.kind
            ));
            continue;
        }
        let mut evidence = source.evidence.clone();
        let mut confidence = source.confidence;
        let lookup = match source.kind.to_ascii_lowercase().as_str()
        {
            "manual" => resolve_manual_source(&config, source),
            "github" => resolve_github_source(&config, source),
            "nexus" => resolve_nexus_source(&config, source, game_root),
            "page" => resolve_page_source(&config, source, game_root),
            other =>
            {
report.skipped.push(format!(
                        "{}: provider `{other}` is not enabled yet",
                        config.id
                    ));
                    continue;
            }
        };
        let resolution = match lookup
        {
            SourceLookup::Resolved(resolution) => resolution,
            SourceLookup::Skipped(note) =>
            {
                report.skipped.push(note);
                continue;
            }
            SourceLookup::Failed(note) =>
            {
                report.errors.push(note);
                continue;
            }
        };
        if let Some(page_evidence) = resolution.evidence
        {
            evidence = Some(page_evidence);
        }
        if let Some(page_confidence) = resolution.confidence
        {
            confidence = Some(page_confidence);
        }
        let latest = resolution.latest;
        let page_url = resolution.page_url;
        let download_url = resolution.download.url;
        let download_name = resolution.download.name;
        let download_sha256 = resolution.download.sha256;
        let download_size = resolution.download.size;
        let latest = latest.as_str();
        let installed = installed_release_version(&config);
        let current = installed.as_deref();
        let scheme = current
            .map(|current| resolved_scheme(&config, current, latest))
            .unwrap_or(VersionScheme::Unknown);
        // presentation-label: scheme_label_text
        let scheme_label_text = current
            .map(|current| scheme_label(&config, current, latest))
            .unwrap_or_else(|| "unknown".to_string());
        let relation = current
            .map(|current| version_relation(scheme, current, latest))
            .unwrap_or(VersionRelation::Unknown);
        let item = UpdateCheckItem {
            mod_id: config.id.clone(),
            current_version: current.map(str::to_string),
            latest_version: latest.to_string(),
            scheme: scheme_label_text.clone(),
            relation,
            status: status_label(current, relation).to_string(),
            source_kind: source.kind.clone(),
            page_url,
            download: DownloadInfo {
                url: download_url,
                name: download_name,
                sha256: download_sha256,
                size: download_size,
            },
            evidence,
            confidence,
            checked_unix,
        };
        write_cache(game_root, &item);
        report.items.push(item);
    }
    if let Some(only) = only
        && !found_requested
    {
        return Err(AppError::Usage(format!("no imported mod `{only}`")));
    }
    write_cache_index(game_root);
    return Ok(report);
}
