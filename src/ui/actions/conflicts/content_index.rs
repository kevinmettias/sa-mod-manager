//! The content and conflict index of the profile's enabled mods, its cached overwrite and compat badges, and focusing the Content tab on one mod.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{log_warn, badge_revision, load_badge_cache, collect_overwrite_states, read_game_version_info, BTreeMap, evaluate_mod_game_compat, BadgeCacheFile, unix_now, store_badge_cache, effective_install_roots, IndexedMod, build_content_index, BTreeSet, collect_overwrite_files, refresh_game_version, read_modloader_priorities, read_modloader_log, collect_script_diagnostics};

pub(in crate::ui) enum ContentFocus
{
    AllFiles,
    ConflictsOnly,
}

impl SanAndreasModUi
{

    /// Jump to the Content tab focused on one mod: scan if needed, then filter
    /// the viewer to that mod's files (optionally only its conflicts). Powers the
    /// per-mod "Show files / Show conflicts" cross-link from the load-order list.
    pub(in crate::ui) fn focus_mod_in_content(&mut self, mod_id: &str, focus: ContentFocus)
    {
        if self.content.index.is_none()
        {
            self.rescan_content();
        }
        self.content.category = None;
        self.content.search = mod_id.to_string();
        self.content.conflicts_only = matches!(focus, ContentFocus::ConflictsOnly);
        self.tab = crate::ui::state::UiTab::Content;
    }
}

impl SanAndreasModUi
{

    /// Load overwrite/compat badges from the per-profile revision cache, or
    /// recompute them, so the mod list shows badges without a manual content
    /// scan. The full file index stays a separate, explicit scan.
    pub(in crate::ui) fn refresh_badge_caches(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(revision) = badge_revision(&game_root, &profile) else {
            self.content.overwrite = None;
            self.content.game_compat = None;
            return;
        };
        if let Some(cache) = load_badge_cache(&game_root, &profile, &revision)
        {
            self.content.overwrite = Some(cache.overwrite);
            self.content.game_compat = Some(cache.game_compat);
            return;
        }
        self.content.overwrite = collect_overwrite_states(&game_root, &profile).ok();
        let compat = read_game_version_info(&game_root).ok().flatten().map(|info| {
            let entries =
                super::super::super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
            let mods_by_id: BTreeMap<&str, &super::super::super::state::ModConfigItem> = self
                .state
                .mods
                .iter()
                .map(|item| (item.config.id.as_str(), item))
                .collect();
            let mut states = BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.enabled)
            {
                let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                    continue;
                };
                    let evaluate_mod_game_compat_value_2 = evaluate_mod_game_compat(&item.config, &info);
                states.insert(
                    entry.id.clone(),
                    evaluate_mod_game_compat_value_2,
                );
            }
            states
        });
        if let Some(compat) = compat
        {
            self.content.game_compat = Some(compat);
        }
        self.persist_badge_cache();
    }
}

impl SanAndreasModUi
{

    /// Store the current badge maps against the profile revision.
    pub(in crate::ui) fn persist_badge_cache(&self)
    {
        let game_root = self.game_root();
        let (Some(overwrite), Some(compat)) =
            (&self.content.overwrite, &self.content.game_compat)
        else
        {
            return;
        };
        let Some(revision) = badge_revision(&game_root, &self.selected_profile) else {
            return;
        };
        let cache = BadgeCacheFile {
            version: 1,
            revision,
            computed_unix: unix_now(),
            overwrite: overwrite.clone(),
            game_compat: compat.clone(),
        };
        if let Err(err) = store_badge_cache(&game_root, &self.selected_profile, &cache)
        {
            log_warn!("could not store the badge cache: {err}");
        }
    }
}

impl SanAndreasModUi
{

    /// Walk the selected profile's enabled mods (in load order) and rebuild the
    /// content/conflict index. Deferred to an explicit call because it reads
    /// every mod's files; the result is cached until state changes.
    pub(in crate::ui) fn rescan_content(&mut self)
    {
        let entries = super::super::super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let mods_by_id: BTreeMap<&str, &super::super::super::state::ModConfigItem> = self
            .state
            .mods
            .iter()
            .map(|item| (item.config.id.as_str(), item))
            .collect();

        let selected = self
            .state
            .selected_profile
            .as_ref()
            .filter(|profile| profile.name == self.selected_profile);
        // Order and winners are a run's own; when a run would be refused there
        // is nothing to show.
        let deployment = match crate::planning::resolve_deployment_of(
            &self.game_root(),
            selected.cloned().unwrap_or_default(),
        )
        {
            Ok(deployment) => deployment,
            Err(err) =>
            {
                self.status = format!("content scan: {err}");
                self.content.index = None;
                return;
            }
        };
        let mut indexed = Vec::new();
        let mut archive_only = Vec::new();
        for entry in &deployment.profile.mods
        {
            let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                continue;
            };
            // A mod the run skips copies nothing: no provider, no winner.
            if !crate::planning::is_mod_config_deployable(&item.config)
            {
                continue;
            }
            // Prefer the extracted library files; fall back to a folder package.
            // An archive that was never imported has no readable tree to index.
            let source_root = item
                .config
                .source_root
                .clone()
                .filter(|path| path.is_dir())
                .or_else(|| {
                    item.config
                        .package
                        .is_dir()
                        .then(|| item.config.package.clone())
                });
            let Some(source_root) = source_root else {
                archive_only.push(entry.id.clone());
                continue;
            };
            let roots = effective_install_roots(&item.config.install_roots, &entry.root_overrides);
            indexed.push(IndexedMod {
                id: entry.id.clone(),
                skip_files: deployment.skip_files.clone(),
                source_root,
                roots,
            });
        }

        let mut index = build_content_index(&self.game_root(), &indexed);
        // The views show each target's winner: the copy a run deploys.
        index.apply_winner_rules(&deployment.winners);
        index.not_indexed.extend(archive_only);
        index.not_indexed.sort();
        index.not_indexed.dedup();
        self.status = format!(
            "content scan: {} files, {} conflicts",
            index.entries.len(),
            index.conflict_count()
        );
        // Files in the game folder's mod areas that no enabled mod provides
        // (MO2's "overwrite") — computed from the index's owned target paths.
        let owned: BTreeSet<String> = index
            .entries
            .iter()
            .map(|entry| entry.target.clone())
            .collect();
        self.overwrite_files = collect_overwrite_files(&self.game_root(), &owned);
        self.content.overwrite =
            collect_overwrite_states(&self.game_root(), &self.selected_profile).ok();
        self.content.game_compat = refresh_game_version(&self.game_root()).ok().map(|refresh| {
            let mut states = BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.enabled)
            {
                let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                    continue;
                };
                    let evaluate_mod_game_compat_value = evaluate_mod_game_compat(&item.config, &refresh.info);
                states.insert(
                    entry.id.clone(),
                    evaluate_mod_game_compat_value,
                );
            }
            states
        });
        self.refresh_update_badges();
        self.persist_badge_cache();
        self.content.index = Some(index);
        // ModLoader's own priority config governs load order within modloader/;
        // read it alongside the scan so the ModLoader viewer can surface it.
        self.modloader_priorities = read_modloader_priorities(&self.game_root());
        // And what ModLoader actually did last run, for the after-the-fact check.
        self.modloader_log = read_modloader_log(&self.game_root());
        // CLEO health for the installed game folder, surfaced in the CLEO viewer.
        self.script_diagnostics = Some(collect_script_diagnostics(&self.game_root()));
    }
}
