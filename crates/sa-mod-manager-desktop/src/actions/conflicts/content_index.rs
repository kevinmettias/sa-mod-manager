//! The content and conflict index of the profile's enabled mods, its cached overwrite and compat badges, and focusing the Content tab on one mod.

use eframe::egui;
use std::path::PathBuf;
use super::super::super::window::ManagerWindow;
use crate::prelude::{
    ContentIndex, FolderLoaderLogSummary, FolderLoaderPriorities, GameCompatEvaluation, ModConfigJson, ModOverwriteState, ProfileJson,
    ProfileModEntry, ScriptDiagnostics, per_mod_flags,
};
use super::{log_warn, badge_revision, load_badge_cache, collect_overwrite_states, read_game_version_info, BTreeMap, evaluate_mod_game_compat, BadgeCacheFile, unix_now, store_badge_cache, effective_install_roots, IndexedMod, build_content_index, BTreeSet, collect_overwrite_files, refresh_game_version, folder_priorities_by_order, read_folder_loader_log, collect_script_diagnostics};

pub(crate) enum ContentFocus
{
    AllFiles,
    ConflictsOnly,
}

impl ManagerWindow
{

    /// Jump to the Content tab focused on one mod: filter the viewer to that
    /// mod's files (optionally only its conflicts). Powers the
    /// per-mod "Show files / Show conflicts" cross-link from the load-order list.
    pub(crate) fn focus_mod_in_content(&mut self, mod_id: &str, focus: ContentFocus)
    {
        self.content.category = None;
        self.content.search = mod_id.to_string();
        self.content.conflicts_only = matches!(focus, ContentFocus::ConflictsOnly);
        self.tab = crate::state::UiTab::Content;
    }
}

impl ManagerWindow
{

    /// Load overwrite/compat badges from the per-profile revision cache, or
    /// recompute them, so the mod list shows badges before the files of the
    /// mods are read.
    pub(crate) fn refresh_badge_caches(&mut self)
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

impl ManagerWindow
{

    /// Store the current badge maps against the profile revision.
    pub(crate) fn persist_badge_cache(&self)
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

/// What a scan reads, taken from the window so that it can run beside it.
pub(crate) struct ScanRequest
{
    game_root: PathBuf,
    profile_name: String,
    profile: ProfileJson,
    /// The mods of the profile, as the list shows them.
    entries: Vec<ProfileModEntry>,
    mods: BTreeMap<String, ModConfigJson>,
}

/// What a scan found.
pub(crate) struct ContentScan
{
    index: ContentIndex,
    /// Files in the folders of mods that no mod which is on provides.
    overwrite_files: Vec<String>,
    overwrite: Option<BTreeMap<String, ModOverwriteState>>,
    game_compat: Option<BTreeMap<String, GameCompatEvaluation>>,
    folder_priorities: Option<FolderLoaderPriorities>,
    loader_log: Option<FolderLoaderLogSummary>,
    script_diagnostics: ScriptDiagnostics,
}

impl ScanRequest
{
    fn of(window: &ManagerWindow) -> Self
    {
        let profile = window.state.selected_profile.as_ref().filter(|profile| return profile.name == window.selected_profile);
        return Self {
            game_root: window.game_root(),
            profile_name: window.selected_profile.clone(),
            profile: profile.cloned().unwrap_or_default(),
            entries: super::super::super::widgets::selected_profile_entries(&window.state, &window.selected_profile),
            mods: window.state.mods.iter().map(|item| return (item.config.id.clone(), item.config.clone())).collect(),
        };
    }

    /// Read the files of the mods that are on, in the order in which they load.
    /// Order and winners are a run's own: where a run would be refused there is
    /// nothing to show but the reason.
    fn run(self) -> Result<ContentScan, String>
    {
        let deployment = crate::planning::resolve_deployment_of(&self.game_root, self.profile.clone()).map_err(|err| return err.to_string())?;
        let mut indexed = Vec::new();
        let mut archive_only = Vec::new();
        for entry in &deployment.profile.mods
        {
            // A mod the run skips copies nothing: no provider, no winner.
            let Some(config) = self.mods.get(&entry.id).filter(|config| return crate::planning::is_mod_config_deployable(config)) else
            {
                continue;
            };
            // Prefer the extracted library files; fall back to a folder package.
            // An archive that was never imported has no readable tree to index.
            let source_root = config
                .source_root
                .clone()
                .filter(|path| return path.is_dir())
                .or_else(|| return config.package.is_dir().then(|| return config.package.clone()));
            let Some(source_root) = source_root else
            {
                archive_only.push(entry.id.clone());
                continue;
            };
            indexed.push(IndexedMod {
                id: entry.id.clone(),
                skip_files: deployment.skip_files.clone(),
                source_root,
                roots: effective_install_roots(&config.install_roots, &entry.root_overrides),
            });
        }
        let mut index = build_content_index(&self.game_root, &indexed);
        // The views show each target's winner: the copy a run deploys.
        index.apply_winner_rules(&deployment.winners);
        index.not_indexed.extend(archive_only);
        index.not_indexed.sort();
        index.not_indexed.dedup();
        let owned: BTreeSet<String> = index.entries.iter().map(|entry| return entry.target.clone()).collect();
        return Ok(ContentScan {
            overwrite_files: collect_overwrite_files(&self.game_root, &owned),
            overwrite: collect_overwrite_states(&self.game_root, &self.profile_name).ok(),
            game_compat: self.game_compat(),
            folder_priorities: folder_priorities_by_order(&self.game_root, &self.profile_name),
            loader_log: read_folder_loader_log(&self.game_root),
            script_diagnostics: collect_script_diagnostics(&self.game_root),
            index,
        });
    }

    fn game_compat(&self) -> Option<BTreeMap<String, GameCompatEvaluation>>
    {
        let refresh = refresh_game_version(&self.game_root).ok()?;
        let judged = self.entries.iter().filter(|entry| return entry.enabled).filter_map(|entry| {
            let config = self.mods.get(&entry.id)?;
            return Some((entry.id.clone(), evaluate_mod_game_compat(config, &refresh.info)));
        });
        return Some(judged.collect());
    }
}

/// Every scan answers the same question, so one revision is enough: what
/// changes the mods makes the next one start.
const REVISION: u64 = 0;

impl ManagerWindow
{
    /// Take in a scan that has ended, and start one when the files were not read
    /// yet or may be others by now. A running action comes first: it may be
    /// moving the very files.
    pub(crate) fn watch_content(&mut self, context: &egui::Context)
    {
        if let Some(result) = self.content.scan.take_finished()
        {
            self.take_content_scan(result);
        }
        if self.is_busy() || self.is_game_loading() || !self.content.scan.is_behind(REVISION)
        {
            return;
        }
        let request = ScanRequest::of(self);
        self.content.scan.start_if_behind(context, REVISION, move || return request.run());
    }

    /// Read the files of the mods again. What is known stays until then.
    pub(crate) fn rescan_content(&mut self)
    {
        self.content.scan.forget();
    }

    /// The mods, their order or the profile may have changed. What was found for
    /// another game or profile goes at once; the rest stays until the files are
    /// read again, so that a switch does not empty the page.
    pub(crate) fn outdate_content(&mut self)
    {
        self.content.scan.abandon();
        let subject = [self.inputs.game_root.clone(), self.selected_profile.clone()];
        if self.content.subject.as_ref() == Some(&subject)
        {
            return;
        }
        self.content.subject = Some(subject);
        self.forget_content();
        self.content.failure = None;
    }

    fn forget_content(&mut self)
    {
        self.content.index = None;
        self.content.listed = None;
        self.content.ladder = None;
        self.content.folds = BTreeMap::new();
        self.content.flags = None;
        self.content.names = BTreeMap::new();
        self.content.pictures = BTreeMap::new();
        self.content.updates = None;
        self.folder_priorities = None;
        self.overwrite_files = Vec::new();
        self.loader_log = None;
        self.script_diagnostics = None;
    }

    fn take_content_scan(&mut self, result: Result<ContentScan, String>)
    {
        let scan = match result
        {
            Ok(scan) => scan,
            Err(reason) =>
            {
                self.forget_content();
                self.content.failure = Some(reason);
                return;
            }
        };
        self.content.failure = None;
        let flags = per_mod_flags(&scan.index);
        let displays: Vec<_> = flags.keys().map(|id| return (id.clone(), self.mod_display(id))).collect();
        self.content.pictures = displays.iter().filter_map(|(id, display)| return Some((id.clone(), display.thumbnail_path.clone()?))).collect();
        self.content.names = displays.into_iter().map(|(id, display)| return (id, display.title)).filter(|(_, title)| return !title.is_empty()).collect();
        self.content.flags = Some(flags);
        self.content.index = Some(scan.index);
        self.content.listed = None;
        self.content.ladder = None;
        self.content.overwrite = scan.overwrite;
        self.content.game_compat = scan.game_compat;
        self.overwrite_files = scan.overwrite_files;
        self.folder_priorities = scan.folder_priorities;
        self.loader_log = scan.loader_log;
        self.script_diagnostics = Some(scan.script_diagnostics);
        self.refresh_update_badges();
        self.persist_badge_cache();
    }

    /// Read the files here and now, for a test that looks at what was found.
    #[cfg(test)]
    pub(crate) fn scan_content_now(&mut self)
    {
        let result = ScanRequest::of(self).run();
        self.take_content_scan(result);
    }
}
