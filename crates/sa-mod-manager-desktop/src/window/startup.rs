//! Building the window's initial state: form defaults, game-version re-evaluation and save-session recovery.

use super::{read_active_profile, PathBuf, Instant, BTreeMap, BTreeSet, refresh_game_version, evaluate_all_game_compat};
use crate::workspace::{cut_off_session, recover_abandoned_sessions};
use super::super::preferences::UiPreferences;
use super::super::state::{ThumbnailCache, UiState};
use super::{CompletionPanelState, SteamPanelState, MapPanelState, SaveSource, FinderState, SaveEditorState, ManagerWindow, UiInputs, TypedFolder, ProfileInputs, SaveInputs, ProfilePatchInputs, PresetInputs, ToolPackageInputs, PanelSummaries, TelemetrySummary, UiFilters, ModStatusFilter, UpdatePanelState, LaunchState, SavePanelState, SaveTitles, LaunchSaveSet, ProfilePanelState, UiContentView};

/// UI defaults and panel dimensions for the main window.
pub(super) const DEFAULT_KEEP_VERSIONS: usize = 3;

pub(super) const SECS_PER_MINUTE: u64 = 60;

/// The archive the game's package suggests for an OpenIV package, or nothing
/// for a game without one.
pub(super) fn suggested_tool_archive(game_root: &std::path::Path) -> String
{
    return crate::game::GameContext::resolve(game_root)
        .tool_package_archive()
        .unwrap_or_default()
        .to_string();
}

impl ManagerWindow
{

    pub(crate) fn new(game_root: PathBuf, preferences: UiPreferences) -> Self
    {
        // The profile looked at last, when this is the game it belonged to.
        let last_profile = preferences.profile.trim();
        let selected_profile = if last_profile.is_empty() || PathBuf::from(preferences.game_root.trim()) != game_root {
            read_active_profile(&game_root)
        } else {
            last_profile.to_string()
        };
        let mut ui = Self {
            inputs: UiInputs {
                game_root: game_root.display().to_string(),
                typed_folder: TypedFolder::default(),
                variant: String::new(),
                import_path: String::new(),
                deep_inspect: false,
                archive_password: String::new(),
                include_all_options: false,
                profiles: ProfileInputs {
                    new: String::new(),
                    copy: String::new(),
                    rename: String::new(),
                    variant: String::new(),
                    adopt: String::new(),
                },
                launch_args: String::new(),
                launch_executable: String::new(),
                save: SaveInputs {
                    query: String::new(),
                    mode: String::new(),
                    root_input: String::new(),
                    backup_dir_input: String::new(),
                    retention_input: String::new(),
                    new_set: String::new(),
                },
                adopt_activate: false,
                adopt_merge: false,
                skip_pattern: String::new(),
                ignore_pattern: String::new(),
                dev_link_target: String::new(),
                artifact_provider: "input-lab".to_string(),
                artifact_format: String::new(),
                winner_pattern: String::new(),
                winner_mod: String::new(),
                patch: ProfilePatchInputs {
                    target: String::new(),
                    operation: "set-key".to_string(),
                    match_text: String::new(),
                    line: String::new(),
                    key: String::new(),
                    value: String::new(),
                    section: String::new(),
                },
                preset: PresetInputs {
                    target: String::new(),
                    from: String::new(),
                    only: String::new(),
                    plan: String::new(),
                },
                tool_package: ToolPackageInputs {
                    mod_id: String::new(),
                    archive: suggested_tool_archive(&game_root),
                    destination: String::new(),
                    all_files: false,
                },
            },
            selected_profile,
            profile_game: game_root,
            status: String::new(),
            state: UiState::default(),
            tab: preferences.tab(),
            pending_journal: None,
            pending_runs: Vec::new(),
            game_child: None,
            game_watch: super::GameWatch::default(),
            active_run: None,
            recovery_focus_applied: false,
            last_pending_watch: Instant::now(),
            readme_proposals: Vec::new(),
            summaries: PanelSummaries {
                analysis: None,
                steam_intercept: None,
                environment_verify: None,
                preflight: None,
                reconstruction: None,
                baseline: None,
                run_plan: None,
            },
            mod_root_edits: BTreeMap::new(),
            telemetry: TelemetrySummary::default(),
            telemetry_search: String::new(),
            library: super::LibraryPanelState::default(),
            filters: UiFilters {
                telemetry_kind: "all".to_string(),
                mod_text: String::new(),
                mod_status: ModStatusFilter::default(),
                mod_category: None,
                mod_conflicts: false,
                mod_user_category: None,
            },
            last_error: None,
            pending_confirm: None,
            update: UpdatePanelState {
                plan: None,
                plan_title: String::new(),
                keep_versions: DEFAULT_KEEP_VERSIONS,
                scope: crate::settings::update_check_scope().to_string(),
                on_start: crate::settings::is_update_check_on_start(),
                interval_minutes: crate::settings::update_check_interval()
                    .map(|interval| interval.as_secs() / SECS_PER_MINUTE)
                    .unwrap_or(0),
                stop_on_error: crate::settings::is_update_stop_on_error(),
                progress: None,
                status: None,
                last_batch: None,
                batches: Vec::new(),
                last_check: None,
                auto_check_started: false,
            },
            environment: None,
            environment_progress: None,
            nexus_key_input: String::new(),
            launch: LaunchState {
                pending_managed: None,
                managed: None,
                vfs: None,
                started_with: LaunchSaveSet::default(),
                last_outcome: None,
            },
            pending_vault_choice: None,
            save_titles: SaveTitles::default(),
            save_panel: SavePanelState {
                launch: LaunchSaveSet::default(),
                history: None,
                sessions: Vec::new(),
                sets: Vec::new(),
                detail: None,
                diff_from: None,
                diff_to: None,
                diff_report: None,
                sessions_checked: false,
                policy: None,
                files: Vec::new(),
                files_error: None,
                set: None,
                snapshots: Vec::new(),
                snapshot_saves: BTreeMap::new(),
                force_restore: false,
                provenance: Vec::new(),
                newest: None,
                last_pref_save: Instant::now(),
            },
            finder: FinderState::default(),
            save_editor: SaveEditorState::default(),
            protection: super::SaveProtection::default(),
            apply_review: None,
            leaving: super::LeavingState::default(),
            completion: CompletionPanelState::default(),
            steam: SteamPanelState::default(),
            map_panel: MapPanelState::default(),
            game_icons: super::GameIcons::default(),
            save_source: SaveSource::default(),
            save_watch: None,
            vfs_accept_writes: false,
            allow_cloud: false,
            completion_gate: None,
            task: None,
            dark_mode: preferences.dark_mode,
            profile_panel: ProfilePanelState {
                root_target_edits: BTreeMap::new(),
                configs: None,
                activate: false,
                title_edit: String::new(),
                description_edit: String::new(),
                display_loaded_for: String::new(),
                compare_left: String::new(),
                compare_right: String::new(),
                compare_report: None,
            },
            content: UiContentView::default(),
            folder_priorities: None,
            overwrite_files: Vec::new(),
            loader_log: None,
            script_diagnostics: None,
            doctor: None,
            health_check: super::health_check::HealthCheck::default(),
            doctor_show_suppressed: false,
            asked_finding: None,
            pending_fetch: None,
            preflight_blocked: false,
            preset_diff: None,
            conflict_report: None,
            force_preflight: false,
            adopt_report: None,
            bootstrap_report: None,
            trash_batches: Vec::new(),
            trash_checked: false,
            force_trash_restore: false,
            state_backups: Vec::new(),
            state_backups_checked: false,
            state_backup_selected: String::new(),
            mod_meta: BTreeMap::new(),
            display_records: BTreeMap::new(),
            names_checked_for: None,
            thumbnails: ThumbnailCache::default(),
            priority_overrides: BTreeMap::new(),
            separators: Vec::new(),
            collapsed_separators: BTreeSet::new(),
            separator_edit: None,
            executables: Vec::new(),
            selected_run_target: 0,
            new_tool_name: String::new(),
            new_tool_path: String::new(),
            new_tool_args: String::new(),
            mod_info: None,
            steam_handoff: None,
            capture: None,
            window_size: preferences.window_size(),
            beside_game: super::beside_game::BesideGame::with(preferences.beside_game),
            prefs_signature: String::new(),
            views: super::remembered_views::RememberedViews::new(preferences.views),
        };
        ui.refresh();
        // A changed game version re-evaluates every mod's compatibility now,
        // instead of waiting for the next manual content scan.
        if let Ok(refresh) = refresh_game_version(&ui.game_root())
            && refresh.changed
        {
            let evaluated = evaluate_all_game_compat(&ui.game_root(), &refresh.info);
            let count = evaluated.len();
            if count > 0
            {
                ui.content.game_compat = Some(evaluated.into_iter().collect());
            }
            ui.status = match refresh.previous_display
            {
                Some(previous) => format!(
                    "game updated from {previous} to {}; compatibility re-evaluated for \
                     {count} mod(s)",
                    refresh.info.display
                ),
                None =>
                {
                    format!(
                        "game version {} recorded; compatibility evaluated for {count} mod(s)",
                        refresh.info.display
                    )
                }
            };
            ui.persist_badge_cache();
        }
        if crate::settings::is_save_auto_recover()
        {
            // One whose game still runs is not cut off, and is left to its launch.
            match recover_abandoned_sessions(&ui.game_root())
            {
                Ok(reports) =>
                {
                    let ended = reports.iter().filter(|report| return report.finished).count();
                    if ended > 0
                    {
                        ui.status = format!("recovered {ended} interrupted save session(s)");
                    }
                }
                Err(err) =>
                {
                    ui.last_error = Some(format!(
                        "automatic save-session recovery failed: {err}"
                    ));
                }
            }
        }
        if let Some(session) = cut_off_session(&ui.game_root())
        {
            ui.status = format!(
                "The last play of {} was cut off. The next launch keeps its progress and puts the saves in order",
                ui.profile_label(&session.profile)
            );
        }
        // Baseline the signature against the state that survived `refresh` (which
        // may have replaced a stale saved profile), so the first frame does not
        // rewrite an unchanged file.
        ui.prefs_signature = ui.current_preferences().signature();
        return ui;
    }
}
