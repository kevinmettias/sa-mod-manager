//! The ordered entries as the content index reads them, and the ones whose files it cannot list.

use crate::prelude::{AppError, IndexedMod, effective_install_roots, read_mod_config_json};
use super::OrderedProfile;

impl OrderedProfile
{
    /// The entries a run deploys, in deployment order, with the roots it
    /// copies. A mod the run skips (disabled in its own mod.json, awaiting
    /// review) is no provider and no winner.
    pub(crate) fn indexed_mods(&self) -> Result<Vec<IndexedMod>, AppError>
    {
        let mut indexed = Vec::new();
        for entry in &self.profile.mods
        {
            let config = read_mod_config_json(&entry.config)?;
            if !super::super::is_mod_config_deployable(&config)
            {
                continue;
            }
            let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
            let source_root = config
                .source_root
                .clone()
                .unwrap_or_else(|| return config.package.clone());
            indexed.push(IndexedMod {
                id: entry.id.clone(),
                skip_files: self.skip_files.clone(),
                source_root,
                roots,
            });
        }
        return Ok(indexed);
    }

    /// Entries a run deploys whose files are only known once their archive is
    /// extracted during the copy, or whose source is gone.
    pub(super) fn unlisted_mods(&self) -> Result<Vec<String>, AppError>
    {
        let mut unlisted = Vec::new();
        for entry in &self.profile.mods
        {
            let config = read_mod_config_json(&entry.config)?;
            if !super::super::is_mod_config_deployable(&config)
            {
                continue;
            }
            let has_copied_root = effective_install_roots(&config.install_roots, &entry.root_overrides)
                .iter()
                .any(|root| return !root.kind.eq_ignore_ascii_case("bootstrap"));
            let is_listed = match &config.source_root
            {
                Some(source_root) => source_root.exists(),
                None => config.package.is_dir(),
            };
            if has_copied_root && !is_listed
            {
                unlisted.push(entry.id.clone());
            }
        }
        return Ok(unlisted);
    }
}
