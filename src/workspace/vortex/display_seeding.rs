//! Seeds an imported download's display record, accepting the hosted Nexus record only when its title matches.

use super::{log_warn, Path, VortexDownload, AppError, state_directory, read_mod_config_json, read_display_meta, write_display_meta, ModDisplayRecord};

pub(super) const MIN_WORD_CHARS: usize = 4;

/// A Vortex download whose hosted presentation should be filled in.
pub(super) struct VortexDisplayRequest<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) mod_id: &'a str,
    pub(super) download: &'a VortexDownload,
    pub(super) domain: Option<&'a str>,
    pub(super) fetch_metadata: bool,
}

pub(super) fn apply_vortex_display(
    request: VortexDisplayRequest<'_>,
) -> Result<(), AppError>
{
    let VortexDisplayRequest {
        game_root,
        mod_id,
        download,
        domain,
        fetch_metadata,
    } = request;
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(mod_id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut records = read_display_meta(&state_root);
    let current = records.get(mod_id).cloned().unwrap_or_default();
    let mut record = super::super::display_meta::local_record(&state_root, &config, Some(&current));
    record.title = Some(download.display_name.clone());
    record.version = download.version.clone().or(record.version);
    record.nexus_domain = domain.map(str::to_string);
    record.nexus_mod_id = download.nexus_mod_id;
    record.page_url = domain
        .zip(download.nexus_mod_id)
        .map(|(domain, id)| format!("https://www.nexusmods.com/{domain}/mods/{id}"));
    if fetch_metadata
        && let (Some(domain), Some(nexus_id)) = (domain, download.nexus_mod_id)
        && super::super::credentials::nexus_api_key().value.is_some()
    {
        match super::super::display_fetch::fetch_nexus_record(
            super::super::display_fetch::NexusRecordFetch {
                state_root: &state_root,
                config: &config,
                domain,
                mod_id: nexus_id,
                current: &record,
                force: true,
            },
        )
        {
            Ok(Some(hosted)) =>
            {
                record = reconcile_hosted_record(record, hosted, &download.display_name);
            }
            Ok(None) => {}
            Err(err) => log_warn!("Vortex metadata not fetched for {mod_id}: {err}"),
        }
    }
    records.insert(mod_id.to_string(), record);
    return write_display_meta(&state_root, &records);
}

/// The record a Vortex import keeps once the hosted record for the Nexus id
/// it guessed has been fetched. The id came from a filename heuristic, so
/// the hosted record is accepted only when its title still resembles the
/// download's title: a numeric version misread as a mod id must not replace
/// the mod with an unrelated page.
pub(super) fn reconcile_hosted_record(
    record: ModDisplayRecord,
    hosted: ModDisplayRecord,
    download_name: &str,
) -> ModDisplayRecord
{
    if is_name_match(hosted.title.as_deref(), download_name)
    {
        return hosted;
    }
    log_warn!("Vortex metadata did not match `{download_name}`; keeping the local name");
    // The guessed id named another mod's page: keeping it would let a later
    // metadata refresh, which does not repeat this check, pull that page in.
    let mut record = record;
    record.nexus_mod_id = None;
    record.page_url = None;
    return record;
}

pub(super) fn is_name_match(hosted: Option<&str>, local: &str) -> bool
{
    let Some(hosted) = hosted
    else
    {
        return false;
    };
    let normalize = |value: &str| -> String {
        value
            .chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let hosted = normalize(hosted);
    let local = normalize(local);
    if hosted.is_empty() || local.is_empty()
    {
        return false;
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if hosted == local || hosted.contains(&local) || local.contains(&hosted)
    {
        return true;
    }
    // Multi-word names often differ by one word ("UE4SS" vs "Prepackaged UE4SS").
    return local
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.len() >= MIN_WORD_CHARS)
        .any(|word| hosted.contains(word));
}
