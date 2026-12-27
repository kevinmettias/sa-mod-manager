//! The corpus gate item: every enabled mod's extracted source exists and matches its import manifest.

use crate::prelude::{
    AppError, HashDepth, Path,
    read_mod_config_json,
};
use super::{GateItem, GateStatus, EVIDENCE_LIMIT};

/// Runtime infrastructure is measured from the bootstrap plan: files a run
/// refuses to copy, whether they are present, and how many are missing.
/// Independently establish that the corpus of enabled sources is intact: every
/// enabled mod's extracted source must exist and match its import manifest.
/// This does not rely on preflight's structural checks.
pub(super) fn collect_corpus_item(
    game_root: &Path,
    profile: &crate::prelude::ProfileJson,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let mut checked = 0usize;
    let mut drifted = Vec::new();
    let mut missing = Vec::new();
    let mut unverifiable = 0usize;
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let has_source = config
            .source_root
            .as_ref()
            .map(|source| source.is_dir())
            .unwrap_or(false)
            || config.package.is_dir();
        if !has_source
        {
            missing.push(config.id.clone());
            continue;
        }
        match crate::prelude::verify_library(game_root, &config, HashDepth::Quick)
        {
            Ok(Some(drift)) if drift.is_drifted() => drifted.push(drift.summary()),
            Ok(Some(_)) => checked = checked.saturating_add(1),
            Ok(None) => unverifiable = unverifiable.saturating_add(1),
            Err(err) =>
            {
                drifted.push(format!("{}: could not be verified: {err}", config.id));
            }
        }
    }
    let status = if !missing.is_empty()
    {
        GateStatus::Blocked
    }
    else if !drifted.is_empty()
    {
        GateStatus::Attention
    }
    else if checked == 0 && unverifiable > 0
    {
        GateStatus::Unknown
    }
    else
    {
        GateStatus::Ok
    };
    let mut evidence = Vec::new();
    for id in missing.iter().take(EVIDENCE_LIMIT)
    {
        evidence.push(format!("missing source: {id}"));
    }
    for line in drifted.iter().take(EVIDENCE_LIMIT)
    {
        evidence.push(line.clone());
    }
    if unverifiable > 0
    {
        evidence.push(format!(
            "{unverifiable} enabled mod(s) have no recorded import manifest to verify against"
        ));
    }
    items.push(GateItem {
        id: "corpus".to_string(),
        title: "Enabled sources match their import manifests".to_string(),
        status,
        detail: format!(
            "{checked} verified clean; {} drifted; {} missing; {unverifiable} without a \
             manifest",
            drifted.len(),
            missing.len()
        ),
        evidence,
    });
    return Ok(());
}
