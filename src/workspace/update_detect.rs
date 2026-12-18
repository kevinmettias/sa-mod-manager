use crate::prelude::*;

mod candidate_selection;
mod readme_links;
mod provider_urls;
mod repository_matching;
mod archive_nexus_ids;

use self::candidate_selection::{CONFIDENCE_GITHUB_URL, CONFIDENCE_NEXUS_URL, detect_candidate};
use self::readme_links::{MAX_SNIPPET_CHARS, is_credit_or_dependency_line, readme_urls};
use self::provider_urls::{github_source, nexus_source};
use self::repository_matching::{is_github_mod_match, mod_tokens};
use self::archive_nexus_ids::{embedded_nexus_id, has_nexus_id_conflict};

/// A provider source found in a mod's readme or analysis notes. It is written
/// unconfirmed: the owner confirms it before the manager queries it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DetectedUpdateSource
{
    pub(crate) mod_id: String,
    pub(crate) source: ModUpdateSource,
    pub(crate) evidence: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateDetectReport
{
    pub(crate) version: u32,
    pub(crate) candidates: Vec<DetectedUpdateSource>,
    pub(crate) skipped: Vec<String>,
    /// Mods whose candidate was stored with `--write`.
    pub(crate) written: Vec<String>,
}

/// Find an update source for each imported mod from its readme/notes links.
/// `write` stores the candidate unconfirmed; nothing is queried here.
pub(crate) fn detect_update_sources(
    game_root: &Path,
    mod_id: Option<&str>,
    write: DryRun,
) -> Result<UpdateDetectReport, AppError>
{
    let write = !write.is_check();
    ensure_state(game_root)?;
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
    let mut report = UpdateDetectReport {
        version: 1,
        candidates: Vec::new(),
        skipped: Vec::new(),
        written: Vec::new(),
    };
    let nexus_domain = super::update_check::default_nexus_domain(game_root);
    let nexus_domain = nexus_domain.as_deref();
    let mut found_requested = false;
    for (dir_id, path) in configs
    {
        let config = match read_mod_config_json(&path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                report.skipped.push(format!("{dir_id}: {err}"));
                continue;
            }
        };
        if let Some(only) = mod_id
            && config.id != only
            && dir_id != only
        {
            continue;
        }
        found_requested = true;
        if config.update_source.is_some()
        {
            report
                .skipped
                .push(format!("{}: already has an update source", config.id));
            continue;
        }
        let Some((source, evidence)) = detect_candidate(&config, nexus_domain) else {
            report
                .skipped
                .push(format!("{}: no Nexus or GitHub link found", config.id));
            continue;
        };
        if write
        {
            set_mod_update_source(game_root, &config.id, Some(&source))?;
            report.written.push(config.id.clone());
        }
        report.candidates.push(DetectedUpdateSource {
            mod_id: config.id.clone(),
            source,
            evidence,
        });
    }
    if let Some(only) = mod_id
        && !found_requested
    {
        return Err(AppError::Usage(format!("no imported mod `{only}`")));
    }
    return Ok(report);
}

#[cfg(test)]
mod tests;
