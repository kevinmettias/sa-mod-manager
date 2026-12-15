//! Refreshing every library mod's local display record in one offline pass and dropping records of removed mods.

use super::{Serialize, Path, AppError, state_directory, read_display_meta, BTreeSet, fs, read_mod_config_json, local_record, write_display_meta};

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct DisplayBackfillReport
{
    pub(crate) updated: usize,
    pub(crate) skipped: usize,
    pub(crate) errors: Vec<String>,
}

/// Fill missing local fields for every library mod in one pass and write the
/// cache once. Network enrichment is a separate step so this stays offline.
pub(crate) fn backfill_display_metadata(
    game_root: &Path,
) -> Result<DisplayBackfillReport, AppError>
{
    let state_root = state_directory(game_root);
    let mods_root = state_root.join("mods");
    let mut records = read_display_meta(&state_root);
    let mut report = DisplayBackfillReport::default();
    if !mods_root.is_dir()
    {
        return Ok(report);
    }
    let mut live_ids = BTreeSet::new();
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
        live_ids.insert(config.id.clone());
        let record = local_record(&state_root, &config, records.get(&config.id));
        records.insert(config.id.clone(), record);
        report.updated = report.updated.saturating_add(1);
    }
    let stale: Vec<String> = records
        .keys()
        .filter(|id| !live_ids.contains(*id))
        .cloned()
        .collect();
    for id in stale
    {
        records.remove(&id);
        report.skipped = report.skipped.saturating_add(1);
    }
    write_display_meta(&state_root, &records)?;
    return Ok(report);
}
