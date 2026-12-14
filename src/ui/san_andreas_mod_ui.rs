use eframe::egui;
/// A window size is a width and a height.
const WINDOW_DIMENSIONS: usize = 2;
use crate::prelude::*;

use super::preferences::UiPreferences;
use super::state::{ThumbnailCache, UiState, UiTab, load_ui_state};

pub(super) const ROW_HEIGHT: f32 = 28.0;
/// Throttle preference writes so dragging the window edge cannot flood the disk;
/// discrete changes (tab, profile, folder) still persist within this window.
const PREF_SAVE_INTERVAL: Duration = Duration::from_secs(1);

/// Who opened the manager window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiOpener
{
    /// Opened by hand: Play starts the game from the window.
    User,
    /// Opened from the Steam launch prompt to choose what to play. Steam
    /// counts every process the prompt starts as the game, this window
    /// included, so a game started from the window left Steam showing the game
    /// as running after it closed, and Steam's Stop then never finished. Play
    /// instead makes the selected profile active and closes the window, and the
    /// prompt launches that profile, so Steam's session ends with the game.
    SteamPrompt,
}

/// What the closed window asks of whoever opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiClosed
{
    /// Nothing: the window was closed.
    Done,
    /// Launch the active profile: Play in a window the Steam prompt opened.
    PlayActiveProfile,
}

/// Play in a window the Steam prompt opened: set before the window closes,
/// read by [`run_ui`] after it has.
#[derive(Clone, Default)]
pub(super) struct SteamHandoff
{
    is_play_requested: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl SteamHandoff
{
    pub(super) fn request_play(&self)
    {
        // atomic-ordering: allow one flag, set once and read once after the window has closed
        self.is_play_requested.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub(super) fn is_play_requested(&self) -> bool
    {
        // atomic-ordering: allow one flag, set once and read once after the window has closed
        return self.is_play_requested.load(std::sync::atomic::Ordering::SeqCst);
    }
}

pub(crate) fn run_ui(cli_game_root: Option<PathBuf>, opener: UiOpener) -> Result<UiClosed, AppError>
{
    let preferences = UiPreferences::load();
    let game_root = resolve_initial_game_root(cli_game_root, &preferences);
    let window_size = preferences.window_size();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(window_size),
        // Use the wgpu backend (DirectX 12 on Windows) instead of glow/OpenGL:
        // OpenGL context creation aborts the process on some Windows driver
        // setups, whereas wgpu is far more broadly compatible.
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let handoff = match opener
    {
        UiOpener::User => None,
        UiOpener::SteamPrompt => Some(SteamHandoff::default()),
    };
    let window_handoff = handoff.clone();
    let application_factory: eframe::AppCreator<'_> = Box::new(move |_| {
        let mut application = SanAndreasModUi::new(game_root, preferences);
        application.open_for_steam(window_handoff);
        let boxed_application: Box<dyn eframe::App> = Box::new(application);
        Ok(boxed_application)
    });
    eframe::run_native("SA Mod Manager", options, application_factory)
        .map_err(|err| AppError::Tool(format!("failed to open UI: {err}")))?;
    if handoff.is_some_and(|handoff| handoff.is_play_requested())
    {
        return Ok(UiClosed::PlayActiveProfile);
    }
    return Ok(UiClosed::Done);
}

/// An explicit `--game`/positional argument always wins; otherwise fall back to
/// the last folder used, then to the compiled default. This keeps a scripted
/// `ui <path>` deterministic while letting the plain `ui` command remember.
fn resolve_initial_game_root(
    cli_game_root: Option<PathBuf>,
    preferences: &UiPreferences,
) -> PathBuf
{
    if let Some(root) = cli_game_root
    {
        return root;
    }
    if !preferences.game_root.trim().is_empty()
    {
        return PathBuf::from(preferences.game_root.trim());
    }
    return crate::settings::default_game_root();
}

/// How the profile mod list filters by activation state, mirroring MO2's
/// Checked/Unchecked category shortcuts.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ModStatusFilter
{
    #[default]
    All,
    Enabled,
    Disabled,
}

/// The active tab of the per-mod info window (MO2's Mod Info dialog).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ModDetailsTab
{
    /// Hosted/local name, author, summary, description and thumbnail.
    #[default]
    Overview,
    Files,
    Conflicts,
    Roots,
    /// Captured rollback versions of this mod's library source.
    Versions,
    /// External-tool steps: files the manager will not copy (OpenIV and
    /// friends), with their choice group and readme evidence.
    Steps,
    Readme,
    /// User annotations: color label, categories, and a freeform note.
    Notes,
}

/// A per-mod detail view (MO2's Mod Info dialog): the file list and any readme
/// text are gathered once when the window opens; conflicts and install roots are
/// read live from the content index / config each frame.
/// Text buffers the owner edits in the Overview and Notes tabs, seeded from
/// the mod's metadata when the window opens.
pub(super) struct ModDetailsEdits
{
    pub(super) display_name: String,
    pub(super) summary: String,
    pub(super) description: String,
    pub(super) note: String,
}

pub(super) struct ModDetailsView
{
    pub(super) id: String,
    pub(super) tab: ModDetailsTab,
    pub(super) edits: ModDetailsEdits,
    /// Relative file paths under the mod's library source root.
    pub(super) files: Vec<String>,
    /// `(relative path, contents)` for readme-like files found in the mod.
    pub(super) readmes: Vec<(String, String)>,
    pub(super) source_root: Option<PathBuf>,
    pub(super) new_category: String,
    /// External-tool step paths this mod shares with another enabled mod, keyed
    /// by lowercase package path (computed when the window opens).
    pub(super) manual_step_peers: BTreeMap<String, Vec<String>>,
    /// Content targets this mod provides in the selected profile, for copying
    /// an asset-picking command (computed when the window opens).
    pub(super) compose_targets: Vec<String>,
    /// The lines this mod loses in one conflicted file, loaded on request from
    /// the Conflicts tab (never recomputed per frame).
    pub(super) conflict_preview: Option<(String, Vec<ProviderDifference>)>,
    /// Game file targets this mod's external steps declare they write (with
    /// any other mods writing the same), loaded on request from the Steps tab.
    pub(super) step_targets: Option<Vec<ManualStepTarget>>,
    /// Captured rollback versions, loaded when the Versions tab is first shown.
    pub(super) versions: Option<Vec<ModVersionEntry>>,
}

/// The saves panel's form: the search query, the default save policy fields,
/// and the name for a new save set snapshotted from the live saves.
pub(super) struct SaveInputs
{
    pub(super) query: String,
    pub(super) mode: String,
    pub(super) root_input: String,
    pub(super) backup_dir_input: String,
    pub(super) retention_input: String,
    pub(super) new_set: String,
}

/// The profile-patch editor's form: a game-relative target and one operation
/// with its operation-specific arguments.
pub(super) struct ProfilePatchInputs
{
    pub(super) target: String,
    pub(super) operation: String,
    pub(super) match_text: String,
    pub(super) line: String,
    pub(super) key: String,
    pub(super) value: String,
    pub(super) section: String,
}

/// Profile management form: create, copy, rename, bind a launch variant, and
/// adopt detected folders into a profile.
pub(super) struct ProfileInputs
{
    pub(super) new: String,
    pub(super) copy: String,
    pub(super) rename: String,
    pub(super) variant: String,
    pub(super) adopt: String,
}

/// Preset remix form (Play panel): a deployed config target, the losing
/// provider to take settings from, optional comma-separated selectors, and a
/// `preset mix-plan` recipe file.
pub(super) struct PresetInputs
{
    pub(super) target: String,
    pub(super) from: String,
    pub(super) only: String,
    pub(super) plan: String,
}

/// OpenIV package builder form (GTA IV): chosen mod, target .rpf, destination
/// folder inside it, and whether non-content files are included.
pub(super) struct OivInputs
{
    pub(super) mod_id: String,
    pub(super) archive: String,
    pub(super) destination: String,
    pub(super) all_files: bool,
}

pub(super) struct UiInputs
{
    pub(super) game_root: String,
    /// Selected launch variant (`iv-ce`, `eflc`, ...); empty means the install default.
    pub(super) variant: String,
    pub(super) import_path: String,
    pub(super) deep_inspect: bool,
    /// Archive password for encrypted packages; held only in memory and never
    /// saved, logged, or put on a command line the manager persists.
    pub(super) archive_password: String,
    /// Import every detected option group instead of skipping optional folders.
    pub(super) include_all_options: bool,
    pub(super) profiles: ProfileInputs,
    pub(super) launch_args: String,
    pub(super) launch_executable: String,
    pub(super) save: SaveInputs,
    pub(super) adopt_activate: bool,
    /// Merge detected folders into an existing profile instead of requiring a
    /// new one (the CLI's `adopt --merge`).
    pub(super) adopt_merge: bool,
    pub(super) skip_pattern: String,
    pub(super) ignore_pattern: String,
    /// Game-relative target for a folder linked as a development package.
    pub(super) dev_link_target: String,
    /// Provider and optional format for linking an external save artifact.
    pub(super) artifact_provider: String,
    pub(super) artifact_format: String,
    pub(super) winner_pattern: String,
    pub(super) winner_mod: String,
    /// Profile-patch editor: target path, operation and its arguments.
    pub(super) patch: ProfilePatchInputs,
    pub(super) preset: PresetInputs,
    pub(super) oiv: OivInputs,
}


pub(super) struct UiContentView
{
    pub(super) index: Option<ContentIndex>,
    /// Effective overwrite state per mod (profile winners applied); absent until
    /// the content scan runs.
    pub(super) overwrite: Option<BTreeMap<String, ModOverwriteState>>,
    /// Effective game-version compatibility per mod, computed with the content
    /// scan from the currently installed version.
    pub(super) game_compat: Option<BTreeMap<String, GameCompatEvaluation>>,
    /// Own and dependency update badges, read from the last `update check`.
    pub(super) updates: Option<BTreeMap<String, UiUpdateBadge>>,
    pub(super) category: Option<ContentCategory>,
    pub(super) search: String,
    pub(super) conflicts_only: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ManagedBackend
{
    Environment,
    Native,
}

#[derive(Clone, Debug, Default)]
pub(super) struct NativeLaunchSettings
{
    pub(super) activate: bool,
    pub(super) force: bool,
    pub(super) variant: Option<String>,
}

/// A managed launch waiting on the user's decision about live saves changed
/// outside the manager, or about to start.
pub(super) struct ManagedLaunchRequest
{
    pub(super) backend: ManagedBackend,
    pub(super) native: Option<NativeLaunchSettings>,
    pub(super) profile: String,
    pub(super) save_set: String,
    pub(super) adapter: Option<String>,
    pub(super) roots: Vec<(String, PathBuf)>,
    pub(super) accept_external: bool,
    pub(super) allow_cloud: bool,
    pub(super) external_changes: Vec<String>,
    /// Non-blocking game-version/executable compatibility warnings.
    pub(super) warnings: Vec<String>,
}

pub(super) enum ManagedLaunchOutcome
{
    Environment(CowLaunchReport),
    Native
    {
        pid: u32,
        exit_code: Option<i32>,
    },
}

pub(super) struct ManagedLaunchReport
{
    pub(super) launch: Result<ManagedLaunchOutcome, AppError>,
    pub(super) ended: Result<SaveSessionEnd, AppError>,
    pub(super) warnings: Vec<String>,
}

/// Which save set the next environment or VFS launch uses. This is a per-run
/// choice; it never rewrites the profile binding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum LaunchSaveSet
{
    /// Bound set, else the profile's default vault (first use prompts).
    #[default]
    Default,
    /// Launch without a managed save session.
    Shared,
    /// Use this set for this launch only.
    Named(String),
}

/// Which launch asked for the first-use vault decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VaultBackend
{
    Environment,
    Vfs,
}

/// A first-use decision: a profile with no bound set is about to get its
/// default vault, and the user chooses whether it inherits the live saves once
/// or starts empty.
pub(super) struct PendingVaultChoice
{
    pub(super) profile: String,
    pub(super) save_set: String,
    pub(super) adapter: Option<String>,
    pub(super) roots: Vec<(String, PathBuf)>,
    pub(super) backend: VaultBackend,
}

#[derive(Clone, Debug, Default)]
pub(super) struct UiUpdateBadge
{
    pub(super) own: bool,
    pub(super) latest: Option<String>,
    pub(super) dependencies: Vec<String>,
}

pub(super) struct UiFilters
{
    pub(super) telemetry_kind: String,
    pub(super) mod_text: String,
    pub(super) mod_status: ModStatusFilter,
    pub(super) mod_category: Option<ContentCategory>,
    pub(super) mod_conflicts: bool,
    pub(super) mod_user_category: Option<String>,
}

pub(super) struct SanAndreasModUi
{
    pub(super) inputs: UiInputs,
    pub(super) selected_profile: String,
    pub(super) status: String,
    pub(super) state: UiState,
    pub(super) tab: UiTab,
    pub(super) pending_journal: Option<PathBuf>,
    pub(super) pending_runs: Vec<PendingRunRecord>,
    pub(super) game_child: Option<std::process::Child>,
    pub(super) active_run: Option<ActiveRun>,
    pub(super) recovery_focus_applied: bool,
    pub(super) last_pending_watch: Instant,
    pub(super) readme_proposals: Vec<ReadmeProposal>,
    /// One-line results for the panels that report an outcome.
    pub(super) summaries: PanelSummaries,
    pub(super) mod_root_edits: BTreeMap<String, ModInstallRootJson>,
    pub(super) telemetry: TelemetrySummary,
    pub(super) telemetry_search: String,
    pub(super) last_error: Option<String>,
    pub(super) pending_confirm: Option<PendingConfirm>,
    /// Update checks, the review modal's plan, and rollback batches.
    pub(super) update: UpdatePanelState,
    /// The selected profile's copy-on-write environment status, cached by
    /// profile name so it is read on tab entry and after each build.
    pub(super) environment: Option<(String, CowStatus)>,
    /// Live file progress for an environment build or rebuild in the worker.
    pub(super) environment_progress:
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        Option<std::sync::Arc<std::sync::Mutex<Option<CowBuildProgress>>>>,
    /// Nexus API key entered in the Health tab; cleared after a successful save.
    pub(super) nexus_key_input: String,
    /// Managed and VFS launches: the pending request, the off-thread runs, and
    /// the last outcome.
    pub(super) launch: LaunchState,
    /// First-use choice for a profile whose default vault does not exist yet.
    pub(super) pending_vault_choice: Option<PendingVaultChoice>,
    /// Save sets, sessions, policy and the selected launch set.
    pub(super) save_panel: SavePanelState,
    /// The floating Save Editor window and its staged edits.
    pub(super) save_editor: SaveEditorState,
    /// Explicit acknowledgement that a provider without write isolation can
    /// modify existing base and mod-source files.
    pub(super) vfs_accept_writes: bool,
    /// Allow this launch to use a cloud-synced save root.
    pub(super) allow_cloud: bool,
    /// The last completion-gate measurement for the selected profile.
    pub(super) completion_gate: Option<CompletionGateReport>,
    pub(super) task: Option<BackgroundTask>,
    pub(super) dark_mode: bool,
    /// Text inputs for the profile lifecycle actions (copy/rename destinations)
    /// and the launch-args editor, mirroring the CLI's profile verbs in the UI.

    /// In-progress per-profile install-root target edits, keyed by
    /// `<mod-id>#<root-source>` (mirrors `mod_root_edits`).
    pub(super) profile_panel: ProfilePanelState,
    /// Cached content/conflict index and active filter state for the selected profile.
    pub(super) content: UiContentView,
    /// ModLoader's own per-folder priorities, read alongside a content scan.
    pub(super) modloader_priorities: Option<ModLoaderPriorities>,
    /// Game-folder files under mod areas that no enabled mod owns (MO2's
    /// "overwrite"), computed during a content scan.
    pub(super) overwrite_files: Vec<String>,
    /// Summary of the last run's `modloader.log` (what ModLoader actually loaded
    /// or failed to), read alongside a content scan. `None` until scanned.
    pub(super) modloader_log: Option<ModLoaderLogSummary>,
    /// CLEO health for the installed game folder (blacklisted plugins, FXT key
    /// conflicts, per-script missing-plugin/capability issues), read alongside a
    /// content scan. `None` until scanned.
    pub(super) cleo_diagnostics: Option<CleoDiagnostics>,
    /// The latest on-demand doctor report. `None` until the Health tab asks for
    /// one; refreshed explicitly so no disk work happens per frame.
    pub(super) doctor: Option<DoctorReport>,
    pub(super) doctor_show_suppressed: bool,
    /// Dependency id awaiting a second click before an explicit fetch.
    pub(super) pending_fetch: Option<String>,
    /// Whether that result blocked the run (drives the summary's colour).
    pub(super) preflight_blocked: bool,
    /// Last preset diff preview for the Play panel's remix form.
    pub(super) preset_diff: Option<PresetProfileDifference>,
    /// The profile's key=value configs, loaded on request by the remix form.
    /// The selected profile's per-mod conflict report (pairs and shared
    /// external-tool targets), loaded on request by the center panel's order
    /// tools (never recomputed per frame).
    pub(super) conflict_report: Option<ModConflictReport>,
    /// Whether the next UI launch writes the managed ModLoader profile into
    /// `modloader.ini` (equivalent to `prepare-run --activate`).
    /// Run even when preflight finds blockers; each override is journaled
    /// (equivalent to `prepare-run --force`).
    pub(super) force_preflight: bool,
    /// Read-only discovery of the installed game for the Import tab.
    pub(super) adopt_report: Option<AdoptReport>,
    /// On-demand runtime-layer verification for the Health tab.
    pub(super) bootstrap_report: Option<BootstrapReport>,
    /// Restorable trash batches, loaded on demand for the Health tab.
    pub(super) trash_batches: Vec<TrashBatch>,
    /// Whether the trash list has been loaded at least once this session.
    pub(super) trash_checked: bool,
    /// Allow a trash restore to replace files that exist at the original path.
    pub(super) force_trash_restore: bool,
    /// Verified control-state snapshots, loaded on demand for the Health tab.
    pub(super) state_backups: Vec<StateBackupEntry>,
    pub(super) state_backups_checked: bool,
    pub(super) state_backup_selected: String,
    /// Profile mod-list filters (MO2's Categories sidebar + Filter box). While
    /// any is active, reordering is disabled so hidden rows can't misdirect it.
    pub(super) filters: UiFilters,
    /// User annotations (categories / color / note) keyed by mod id.
    pub(super) mod_meta: BTreeMap<String, ModMeta>,
    /// Provider presentation metadata (hosted/local names, summaries, pictures).
    pub(super) display_records: BTreeMap<String, ModDisplayRecord>,
    pub(super) thumbnails: ThumbnailCache,
    /// Per-profile ModLoader priority overrides (folder → priority; 0 = disabled
    /// in ModLoader), applied to modloader.ini on demand.
    pub(super) modloader_overrides: BTreeMap<String, i32>,
    /// Load-order separators (labeled group dividers) for the selected profile.
    pub(super) separators: Vec<Separator>,
    /// Ids of separators whose sections are collapsed in the list (UI-only).
    pub(super) collapsed_separators: BTreeSet<String>,
    /// The separator currently being renamed: `(id, in-progress name)`.
    pub(super) separator_edit: Option<(String, String)>,
    /// Configured external run targets (MO2's executables), loaded from disk.
    pub(super) executables: Vec<Executable>,
    /// Selected run target: 0 = play the current profile, 1.. = `executables[n-1]`.
    pub(super) selected_run_target: usize,
    pub(super) new_tool_name: String,
    pub(super) new_tool_path: String,
    pub(super) new_tool_args: String,
    /// The per-mod info window, when open (MO2's Mod Info dialog).
    pub(super) mod_info: Option<ModDetailsView>,
    /// Set when the Steam launch prompt opened the window: Play then hands
    /// the selected profile back to the prompt instead of launching it here.
    pub(super) steam_handoff: Option<SteamHandoff>,
    window_size: [f32; WINDOW_DIMENSIONS],
    prefs_signature: String,
}

/// Managed and VFS launches: a request awaiting confirmation, the off-thread
/// receivers, and the last managed-launch outcome shown in the status bar.
pub(super) struct LaunchState
{
    /// A managed environment launch awaiting confirmation.
    pub(super) pending_managed: Option<ManagedLaunchRequest>,
    /// A managed environment launch running off the UI thread.
    pub(super) managed: Option<std::sync::mpsc::Receiver<Result<ManagedLaunchReport, AppError>>>,
    /// A VFS launch running off the UI thread (it blocks until the game exits).
    pub(super) vfs: Option<std::sync::mpsc::Receiver<Result<VfsLaunchReport, AppError>>>,
    /// The most recent managed-launch outcome, for the status bar.
    pub(super) last_outcome: Option<String>,
}

/// Profile-editing state that is not the active selection itself: the
/// per-profile install-root target edits, the profile's configs for the remix
/// form, whether the next launch activates the profile, and the display
/// title/description edit buffers.
pub(super) struct ProfilePanelState
{
    /// In-progress per-profile install-root target edits, keyed by
    /// `<mod-id>#<root-source>` (mirrors `mod_root_edits`).
    pub(super) root_target_edits: BTreeMap<String, String>,
    /// The profile's key=value configs, loaded on request by the remix form.
    pub(super) configs: Option<Vec<ProfileConfig>>,
    /// Whether the next UI launch writes the managed ModLoader profile into
    /// `modloader.ini` (equivalent to `prepare-run --activate`).
    pub(super) activate: bool,
    /// Edit buffers for the selected profile's display title/description.
    pub(super) title_edit: String,
    pub(super) description_edit: String,
    pub(super) display_loaded_for: String,
    /// Compare-profiles inputs and the last computed diff.
    pub(super) compare_left: String,
    pub(super) compare_right: String,
    pub(super) compare_report: Option<ProfileDiffReport>,
}

/// The one-line outcome each panel shows: analysis, the Steam launch prompt,
/// environment verification, preflight, save reconstruction, baseline, and the
/// plan-run preview.
pub(super) struct PanelSummaries
{
    pub(super) analysis: Option<String>,
    /// Last Steam launch-prompt install/status message shown on the Game page.
    pub(super) steam_intercept: Option<String>,
    pub(super) environment_verify: Option<String>,
    /// Last preflight result, shown in the Play panel.
    pub(super) preflight: Option<String>,
    /// Last save-reconstruction result, shown in the Saves panel.
    pub(super) reconstruction: Option<String>,
    /// Last baseline create/diff result, shown in Health.
    pub(super) baseline: Option<String>,
    /// Last plan-run preview, shown in the Play panel.
    pub(super) run_plan: Option<String>,
}

/// Update-check settings and results: the editable policy choices, the review
/// modal's built plan, the live apply progress, the per-mod check status, and
/// the rollback batches.
pub(super) struct UpdatePanelState
{
    /// A built update plan awaiting the review modal's Apply.
    pub(super) plan: Option<UpdatePlan>,
    pub(super) plan_title: String,
    /// Captured versions to keep per mod when pruning update state.
    pub(super) keep_versions: usize,
    /// Editable update-check settings; written to the user config and applied on
    /// the next manager start.
    pub(super) scope: String,
    pub(super) on_start: bool,
    pub(super) interval_minutes: u64,
    pub(super) stop_on_error: bool,
    /// Live download/import progress for an update apply running in the worker.
    // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
    pub(super) progress: Option<std::sync::Arc<std::sync::Mutex<Option<UpdateApplyProgress>>>>,
    /// The last check result per mod, for the Health tab's library-wide view.
    pub(super) status: Option<BTreeMap<String, UpdateCheckItem>>,
    /// The newest update batch, offered as a one-click rollback.
    pub(super) last_batch: Option<UpdateBatch>,
    /// Recent batches, newest first, for per-batch rollback.
    pub(super) batches: Vec<UpdateBatch>,
    /// When the last update check was started, for the configured interval.
    pub(super) last_check: Option<Instant>,
    pub(super) auto_check_started: bool,
}

/// Everything the Saves panel and save-set launch path hold: the set chosen for
/// the next run, recent sessions and sets, the revision/diff views, the live
/// save policy and discovered save files and snapshots, and the per-frame
/// preference-save clock.
pub(super) struct SavePanelState
{
    /// Save set chosen for the next environment/VFS launch (per run).
    pub(super) launch: LaunchSaveSet,
    /// Recent save sessions and sets for the Health tab.
    pub(super) sessions: Vec<SaveSession>,
    pub(super) sets: Vec<SaveSetSummary>,
    /// The revision list shown when a set's Revisions button is used.
    pub(super) detail: Option<SaveSetIndex>,
    pub(super) diff_from: Option<String>,
    pub(super) diff_to: Option<String>,
    pub(super) diff_report: Option<SaveSetDiff>,
    pub(super) sessions_checked: bool,
    /// Save policy and discovered slots for the Saves tab.
    pub(super) policy: Option<ResolvedSavePolicy>,
    pub(super) files: Vec<SaveFile>,
    pub(super) snapshots: Vec<SaveSnapshotSummary>,
    /// Allow `saves restore` to replace a save newer than the snapshot.
    pub(super) force_restore: bool,
    pub(super) provenance: Vec<serde_json::Value>,
    pub(super) last_pref_save: Instant,
}

/// The Save Editor window: the save currently loaded for browsing, the visible
/// rows after filtering, and the edits staged until the owner applies them.
#[derive(Default)]
pub(super) struct SaveEditorState
{
    pub(super) open: bool,
    pub(super) path_input: String,
    pub(super) loaded: Option<SaveEditorLoaded>,
    pub(super) search: String,
    pub(super) block_filter: Option<usize>,
    pub(super) filtered: Vec<usize>,
    pub(super) filter_signature: String,
    pub(super) edits: BTreeMap<String, String>,
    pub(super) new_address: String,
    pub(super) new_value: String,
    pub(super) output_input: String,
    pub(super) preset_choice: usize,
    pub(super) message: Option<String>,
    pub(super) error: Option<String>,
}

/// One opened save in the Save Editor: its bytes, typed field rows, original
/// values for diffing, and the parser's summary and notes.
pub(super) struct SaveEditorLoaded
{
    pub(super) path: PathBuf,
    pub(super) save: SaSaveFile,
    pub(super) rows: Vec<SaveEditorRow>,
    pub(super) originals: BTreeMap<String, String>,
    pub(super) summary: String,
    pub(super) notes: Vec<String>,
}

/// One addressable field row in the Save Editor.
#[derive(Clone)]
pub(super) struct SaveEditorRow
{
    pub(super) address: String,
    pub(super) value: String,
    pub(super) block: usize,
    pub(super) kind: FieldKind,
}

/// A destructive action awaiting user confirmation in a modal dialog.
pub(super) struct PendingConfirm
{
    pub(super) title: String,
    pub(super) message: String,
    pub(super) confirm_label: String,
    pub(super) action: ConfirmAction,
}

pub(super) enum ConfirmAction
{
    RemoveMod(String),
    RemoveLibraryMod(String),
    RestoreSave(String),
    PruneModloaderProfiles,
    CleanSelectedRun,
    CleanRunRecord(PendingRunRecord),
    CleanFinishedRuns,
    DeleteProfile(String),
    RestoreTrash(String),
    RestoreStateBackup(String),
    EmptyTrash,
    RecoverInstall,
    RollbackMod { mod_id: String, key: String },
    RollbackUpdateBatch(String),
    DetectUpdateSources,
    RecoverSaveSessions,
    DeleteEnvironment(String),
    UnlinkDevPackage(String),
}

/// A long-running operation executing off the UI thread. The UI polls
/// `receiver` each frame and stays responsive (spinner) until it completes.
pub(super) struct BackgroundTask
{
    pub(super) label: String,
    receiver: std::sync::mpsc::Receiver<TaskResult>,
}

pub(super) enum TaskResult
{
    Import(Result<(), AppError>),
    Analyze(Result<Box<PackageReport>, AppError>),
    Play(Result<(ActiveRun, std::process::Child), AppError>),
    UpdateCheck(Result<UpdateCheckReport, AppError>),
    UpdateApply(Result<UpdateApplyReport, AppError>),
    EnvironmentBuilt(Result<CowBuildReport, AppError>),
    EnvironmentVerified(Result<CowVerifyReport, AppError>),
    EnvironmentLaunched(Result<CowLaunchReport, AppError>),
    DisplayRefreshed(Result<DisplayRefreshReport, AppError>),
    VortexImported(Result<VortexImportReport, AppError>),
}

/// The in-memory context of the run currently launched by this manager session.
/// Held so that when the game process exits we can record a full outcome (exit
/// code, duration, launch args) — detail that only exists while we own the child
/// handle and is lost across a manager restart.
pub(super) struct ActiveRun
{
    pub(super) journal: PathBuf,
    pub(super) txid: String,
    pub(super) profile: String,
    pub(super) launch_args: Vec<String>,
    pub(super) started_unix: u64,
    /// Held for the whole game session so no other prepare/cleanup can touch the
    /// game folder while this UI run is live.
    pub(super) _run_lock: Option<RunLock>,
}

#[derive(Clone)]
pub(super) struct PendingRunRecord
{
    pub(super) journal: PathBuf,
    pub(super) pid: Option<u32>,
    pub(super) status: PendingRunStatus,
    pub(super) detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PendingRunStatus
{
    Running,
    Stale,
    Unknown,
    Invalid,
}

#[derive(Clone)]
pub(super) struct ReadmeProposal
{
    pub(super) action: String,
    pub(super) proposed_install: String,
    pub(super) evidence: String,
    pub(super) source_readme: String,
    pub(super) line_number: usize,
    pub(super) confidence: f32,
    pub(super) review_state: ReadmeProposalState,
    pub(super) normalized_text: String,
    pub(super) reasons: Vec<String>,
    /// Raw source/target the instruction referenced, retained so a Copy proposal
    /// can be promoted into a mod-config install root on demand.
    pub(super) source: Option<String>,
    pub(super) target: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReadmeProposalState
{
    AutoSelected,
    NeedsReview,
    WarningOnly,
}

#[derive(Clone, Default)]
pub(super) struct TelemetrySummary
{
    pub(super) imports: usize,
    pub(super) journals: usize,
    pub(super) run_journals: usize,
    pub(super) failed_launches: usize,
    pub(super) install_journals: usize,
    pub(super) copied_files: usize,
    pub(super) new_files: usize,
    pub(super) overwritten_files: usize,
    pub(super) blocked_bootstrap: usize,
    pub(super) missing_sources: usize,
    pub(super) pending_cleanup: usize,
    pub(super) recent_events: Vec<TelemetryEvent>,
    pub(super) mod_history: Vec<ModTelemetry>,
}

#[derive(Clone)]
pub(super) struct TelemetryEvent
{
    pub(super) created_unix: u64,
    pub(super) kind: String,
    pub(super) title: String,
    pub(super) detail: String,
}

#[derive(Clone, Default)]
pub(super) struct ModTelemetry
{
    pub(super) id: String,
    pub(super) imports: usize,
    pub(super) runs: usize,
    pub(super) installs: usize,
    pub(super) copied_files: usize,
    pub(super) overwritten_files: usize,
    pub(super) missing_sources: usize,
    pub(super) blocked_bootstrap: usize,
    pub(super) last_seen_unix: u64,
}

impl fmt::Display for ReadmeProposalState
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            ReadmeProposalState::AutoSelected => write!(f, "auto-selected"),
            ReadmeProposalState::NeedsReview => write!(f, "needs review"),
            ReadmeProposalState::WarningOnly => write!(f, "warning only"),
        };
    }
}

impl fmt::Display for PendingRunStatus
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            PendingRunStatus::Running => write!(f, "running"),
            PendingRunStatus::Stale => write!(f, "finished"),
            PendingRunStatus::Unknown => write!(f, "unknown"),
            PendingRunStatus::Invalid => write!(f, "invalid"),
        };
    }
}
use egui::Key;
/// UI defaults and panel dimensions for the main window.
const DEFAULT_KEEP_VERSIONS: usize = 3;
const SECS_PER_MINUTE: u64 = 60;
const TOOLBAR_HEIGHT: f32 = 34.0;
const LEFT_PANEL_WIDTH: f32 = 190.0;
const CENTER_PANEL_WIDTH: f32 = 560.0;
const EVENT_HISTORY_LIMIT: usize = 200;

impl SanAndreasModUi
{

    pub(super) fn new(game_root: PathBuf, preferences: UiPreferences) -> Self
    {
        let selected_profile = if preferences.profile.trim().is_empty() {
            "default".to_string()
        } else {
            preferences.profile.trim().to_string()
        };
        let mut ui = Self {
            inputs: UiInputs {
                game_root: game_root.display().to_string(),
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
                oiv: OivInputs {
                    mod_id: String::new(),
                    archive: "update/update.rpf".to_string(),
                    destination: String::new(),
                    all_files: false,
                },
            },
            selected_profile,
            status: String::new(),
            state: UiState::default(),
            tab: preferences.tab(),
            pending_journal: None,
            pending_runs: Vec::new(),
            game_child: None,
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
                last_outcome: None,
            },
            pending_vault_choice: None,
            save_panel: SavePanelState {
                launch: LaunchSaveSet::default(),
                sessions: Vec::new(),
                sets: Vec::new(),
                detail: None,
                diff_from: None,
                diff_to: None,
                diff_report: None,
                sessions_checked: false,
                policy: None,
                files: Vec::new(),
                snapshots: Vec::new(),
                force_restore: false,
                provenance: Vec::new(),
                last_pref_save: Instant::now(),
            },
            save_editor: SaveEditorState::default(),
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
            content: UiContentView {
                index: None,
                overwrite: None,
                game_compat: None,
                updates: None,
                category: None,
                search: String::new(),
                conflicts_only: false,
            },
            modloader_priorities: None,
            overwrite_files: Vec::new(),
            modloader_log: None,
            cleo_diagnostics: None,
            doctor: None,
            doctor_show_suppressed: false,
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
            thumbnails: ThumbnailCache::default(),
            modloader_overrides: BTreeMap::new(),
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
            window_size: preferences.window_size(),
            prefs_signature: String::new(),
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
            match recover_save_sessions(&ui.game_root())
            {
                Ok(reports) if !reports.is_empty() =>
                {
                    ui.status = format!(
                        "recovered {} interrupted save session(s)",
                        reports.len()
                    );
                }
                Ok(_) => {}
                Err(err) =>
                {
                    ui.last_error = Some(format!(
                        "automatic save-session recovery failed: {err}"
                    ));
                }
            }
        }
        if let Some(session) = active_session(&ui.game_root())
        {
            ui.status = format!(
                "interrupted save session {} is pending; run `saves session recover`",
                session.session_id
            );
        }
        // Baseline the signature against the state that survived `refresh` (which
        // may have replaced a stale saved profile), so the first frame does not
        // rewrite an unchanged file.
        ui.prefs_signature = ui.current_preferences().signature();
        return ui;
    }
}


impl SanAndreasModUi
{

    pub(super) fn game_root(&self) -> PathBuf
    {
        let trimmed_root = self.inputs.game_root.trim();
        return PathBuf::from(trimmed_root);
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh(&mut self)
    {
        match self.reload_state()
        {
            Ok(()) => {
                self.status = self
                    .pending_cleanup_summary()
                    .unwrap_or_else(|| "ready".to_string());
            }
            Err(err) => self.status = err.to_string(),
        }
    }
}


impl SanAndreasModUi
{

    /// Follow the picker to `profile` after an action that created, copied,
    /// renamed or deleted one, and reload everything profile-scoped for it.
    /// The action's own reload ran under the old selection, which may no
    /// longer exist; without this the UI would hold another profile's mods,
    /// separators and ModLoader overrides under the new name. The action's
    /// status message is kept.
    pub(super) fn select_profile_after_action(&mut self, profile: String)
    {
        self.selected_profile = profile;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn reload_state(&mut self) -> Result<(), AppError>
    {
        let state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        if !state
            .profiles
            .iter()
            .any(|name| name == &self.selected_profile)
        {
            let active = read_active_profile(&self.game_root());
            self.selected_profile = if state.profiles.iter().any(|name| name == &active)
            {
                active
            }
            else
            {
                state
                    .profiles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "default".to_string())
            };
            self.state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        }
        else
        {
            self.state = state;
        }
        self.refresh_pending_runs();
        self.telemetry =
            load_telemetry_summary(&self.game_root(), self.pending_runs.len()).unwrap_or_default();
        // Any edit that reloads state (toggle, reorder, import, profile switch)
        // can change what materializes, so drop the cached content index; the
        // viewer re-scans on demand.
        self.content.index = None;
        self.content.updates = None;
        // Overwrite/compat badges come from the per-profile revision cache (or a
        // cheap recompute), so they never wait for a manual content scan.
        self.refresh_badge_caches();
        self.modloader_priorities = None;
        self.overwrite_files = Vec::new();
        self.modloader_log = None;
        self.cleo_diagnostics = None;
        // The environment's staleness depends on the profile; re-read it on the
        // next Play-tab visit rather than trusting a pre-edit status.
        self.environment = None;
        self.executables = read_executables(&state_directory(&self.game_root()));
        // Save-set names feed the per-launch picker; re-read with the rest of
        // the profile state so an external create/branch shows up.
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.mod_meta = read_mod_meta(&state_directory(&self.game_root()));
        self.display_records = read_display_meta(&state_directory(&self.game_root()));
        self.thumbnails.retain_existing();
        if self.profile_panel.display_loaded_for != self.selected_profile
        {
            let display = self
                .state
                .profile_displays
                .get(&self.selected_profile)
                .cloned()
                .unwrap_or_default();
            self.profile_panel.title_edit = display.title.unwrap_or_default();
            self.profile_panel.description_edit = display.description.unwrap_or_default();
            self.profile_panel.display_loaded_for = self.selected_profile.clone();
        }
        self.separators =
            read_separators(&state_directory(&self.game_root()), &self.selected_profile);
        self.modloader_overrides =
            read_modloader_overrides(&state_directory(&self.game_root()), &self.selected_profile);
        // Keep the run-target selection in range if a tool was removed elsewhere.
        if self.selected_run_target > self.executables.len()
        {
            self.selected_run_target = 0;
        }
        return Ok(());
    }
}


impl SanAndreasModUi
{

    pub(super) fn run_action(
        &mut self,
        success_message: &str,
        action: impl FnOnce(&Path) -> Result<(), AppError>,
    )
    {
        let result = action(&self.game_root());
        let status_result = result.map(|_| success_message.to_string());
        self.set_action_result(success_message, status_result);
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_action_result(
        &mut self,
        success_message: &str,
        result: Result<String, AppError>,
    )
    {
        match result
        {
            Ok(detail) => {
                self.last_error = None;
                self.status = if detail == success_message {
                    success_message.to_string()
                } else {
                    format!("{success_message}: {detail}")
                };
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Surface an error both transiently (status bar) and persistently (a
    /// dismissible banner), so it is not lost the moment the next status arrives.
    pub(super) fn record_error(&mut self, err: AppError)
    {
        let text = err.to_string();
        self.status = text.clone();
        self.last_error = Some(text);
    }
}


impl SanAndreasModUi
{

    /// Start a long-running operation off the UI thread. Only one runs at a time;
    /// the worker wakes the UI via `request_repaint` when it finishes.
    pub(super) fn spawn_task(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        work: impl FnOnce() -> TaskResult + Send + 'static,
    )
    {
        if self.task.is_some()
        {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work();
            if sender.send(result).is_err()
            {
                log_warn!("background task finished after its receiver was dropped");
            }
            ctx.request_repaint();
        });
        self.last_error = None;
        self.status = format!("working: {label}…");
        self.task = Some(BackgroundTask {
            label: label.to_string(),
            receiver,
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn poll_task(&mut self)
    {
        let Some(task) = self.task.as_ref() else {
            return;
        };
        match task.receiver.try_recv()
        {
            Ok(result) => {
                self.task = None;
                self.apply_task_result(result);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.task = None;
                self.record_error(AppError::Tool(
                    "background task ended unexpectedly".to_string(),
                ));
            }
        }
    }
}


impl SanAndreasModUi
{

    fn apply_task_result(&mut self, result: TaskResult)
    {
        match result
        {
            TaskResult::Import(result) => self.set_action_result(
                "imported package",
                result.map(|_| "imported package".into()),
            ),
            TaskResult::Analyze(result) => self.apply_analysis(result.map(|report| *report)),
            TaskResult::Play(result) => self.apply_play(result),
            TaskResult::UpdateCheck(result) => self.apply_update_check(result),
            TaskResult::UpdateApply(result) => self.apply_update_apply(result),
            TaskResult::EnvironmentBuilt(result) => self.apply_environment_built(result),
            TaskResult::EnvironmentVerified(result) => {
                self.apply_environment_verified(result)
            }
            TaskResult::EnvironmentLaunched(result) => {
                self.apply_environment_launched(result)
            }
            TaskResult::DisplayRefreshed(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "metadata: {} refreshed, {} skipped, {} error(s)",
                            report.refreshed.len(),
                            report.skipped.len(),
                            report.errors.len()
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
            TaskResult::VortexImported(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "Vortex: {} imported, {} skipped, {} failed",
                            report.imported, report.skipped, report.failed
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn is_busy(&self) -> bool
    {
        return self.task.is_some();
    }
}


impl SanAndreasModUi
{

    pub(super) fn task_label(&self) -> Option<&str>
    {
        return self.task.as_ref().map(|task| task.label.as_str());
    }
}


impl SanAndreasModUi
{

    /// Queue a destructive action for modal confirmation instead of running it.
    pub(super) fn request_confirm(&mut self, pending_confirm: PendingConfirm)
    {
        self.pending_confirm = Some(pending_confirm);
    }
}


impl SanAndreasModUi
{

    pub(super) fn run_confirmed_action(&mut self, action: ConfirmAction)
    {
        match action
        {
            ConfirmAction::RemoveMod(mod_id) => self.remove_mod_from_profile(&mod_id),
            ConfirmAction::RemoveLibraryMod(mod_id) => self.remove_mod_from_library(&mod_id),
            ConfirmAction::RestoreSave(snapshot) => self.restore_save_snapshot_now(&snapshot),
            ConfirmAction::PruneModloaderProfiles => self.prune_modloader_profiles(),
            ConfirmAction::CleanSelectedRun => self.cleanup_pending_run(),
            ConfirmAction::CleanRunRecord(record) => self.cleanup_pending_run_record(record),
            ConfirmAction::CleanFinishedRuns => self.cleanup_stale_pending_runs(),
            ConfirmAction::DeleteProfile(name) => self.delete_selected_profile(&name),
            ConfirmAction::RestoreTrash(name) => self.restore_trash_batch(&name),
            ConfirmAction::RestoreStateBackup(id) => self.restore_state_backup_now(&id),
            ConfirmAction::EmptyTrash => self.empty_trash_now(),
            ConfirmAction::RecoverInstall => self.recover_install_now(),
            ConfirmAction::RollbackMod { mod_id, key } => {
                self.rollback_mod_now(&mod_id, &key)
            }
            ConfirmAction::DeleteEnvironment(profile) => {
                self.delete_environment_now(&profile)
            }
            ConfirmAction::UnlinkDevPackage(id) => {
                self.unlink_dev_package_now(&id)
            }
            ConfirmAction::RollbackUpdateBatch(batch_id) => {
                self.rollback_update_batch_now(&batch_id)
            }
            ConfirmAction::DetectUpdateSources => self.detect_all_update_sources_now(),
            ConfirmAction::RecoverSaveSessions => self.recover_save_sessions_now(),
        }
    }
}


const TAB_KEYS: [(Key, UiTab); 9] = [
    (Key::Num1, UiTab::Content),
    (Key::Num2, UiTab::Import),
    (Key::Num3, UiTab::Run),
    (Key::Num4, UiTab::Mods),
    (Key::Num5, UiTab::Telemetry),
    (Key::Num6, UiTab::Home),
    (Key::Num7, UiTab::Health),
    (Key::Num8, UiTab::Saves),
    (Key::Num9, UiTab::Game),
];
impl SanAndreasModUi
{
    /// Apply the chosen light/dark palette. Cheap to call each frame, and doing so
    /// keeps the window in sync the instant the toggle flips.
    fn apply_theme(&self, ctx: &egui::Context)
    {
        let visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        ctx.set_visuals(visuals);
    }

    /// Keyboard access: Ctrl/Cmd+1..9 jump to a tab,
    /// Ctrl/Cmd+R reloads, and Escape dismisses the error banner. The confirm
    /// modal owns Escape/backdrop while it is open (see `confirm_modal`).
    fn handle_shortcuts(&mut self, ctx: &egui::Context)
    {
        use egui::{Key, Modifiers};
        let editing = ctx.memory(|memory| memory.focused().is_some());
        // When nothing is focused and no modal is up, Escape clears the banner.
        // While a field is focused, leave Escape to egui so it defocuses instead.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !editing
            && self.pending_confirm.is_none()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.last_error = None;
        }
        // Do not steal navigation/reload chords while the user is typing (Ctrl+R
        // would reload mid-edit) or while the modal should hold focus.
        if editing || self.pending_confirm.is_some()
        {
            return;
        }
        // Detail-pane tabs, matching the strip order in `detail_panel`.
        for (key, tab) in TAB_KEYS
        {
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, key))
            {
                self.tab = tab;
            }
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::R))
        {
            self.refresh();
        }
    }

    /// Track the live window size and persist preferences at most once per
    /// interval, and only when something actually changed.
    fn persist_preferences_if_changed(&mut self, ctx: &egui::Context)
    {
        let size = ctx.input(|input| input.screen_rect().size());
        self.window_size = [size.x, size.y];
        if self.save_panel.last_pref_save.elapsed() < PREF_SAVE_INTERVAL
        {
            return;
        }
        let preferences = self.current_preferences();
        let signature = preferences.signature();
        self.save_panel.last_pref_save = Instant::now();
        if signature == self.prefs_signature
        {
            return;
        }
        preferences.save();
        self.prefs_signature = signature;
    }

    /// Snapshot the session state that is worth remembering between runs.
    fn current_preferences(&self) -> UiPreferences
    {
        return UiPreferences {
            game_root: self.inputs.game_root.clone(),
            profile: self.selected_profile.to_owned(),
            tab: self.tab.as_key().to_string(),
            dark_mode: self.dark_mode,
            width: self.window_size[0],
            height: self.window_size[1],
        };
    }
}

impl eframe::App for SanAndreasModUi
{
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame)
    {
        self.apply_theme(context);
        self.handle_shortcuts(context);
        self.poll_task();
        self.poll_managed_launch();
        self.poll_vfs_launch();
        self.maybe_auto_check_updates(context);
        self.handle_file_drops(context);
        self.tick_pending_run_watcher();
        context.request_repaint_after(crate::settings::pending_run_watch_interval());
        // MO2-style single-page shell: a top toolbar, a left filters column, the
        // mod list as the always-visible centre, a right tabbed detail pane, and a
        // bottom status bar — no full-page tab switching.
        egui::TopBottomPanel::top("toolbar").show(context, |ui| self.toolbar(ui));
        self.error_banner(context);
        egui::TopBottomPanel::bottom("status")
            .exact_height(TOOLBAR_HEIGHT)
            .show(context, |ui| self.status_bar(ui));
        egui::SidePanel::left("filters")
            .resizable(true)
            .default_width(LEFT_PANEL_WIDTH)
            .show(context, |ui| self.filters_panel(ui));
        egui::SidePanel::right("detail")
            .resizable(true)
            .default_width(CENTER_PANEL_WIDTH)
            .show(context, |ui| self.detail_panel(ui));
        egui::CentralPanel::default().show(context, |ui| self.mods_center_panel(ui));
        self.mod_details_window(context);
        self.save_editor_window(context);
        self.confirm_modal(context);
        self.update_plan_modal(context);
        self.managed_launch_modal(context);
        self.vault_choice_modal(context);
        self.persist_preferences_if_changed(context);
    }

    /// A final flush on close captures a resize made in the last throttle window.
    fn on_exit(&mut self)
    {
        self.current_preferences().save();
    }
}

fn load_telemetry_summary(
    game_root: &Path,
    pending_cleanup: usize,
) -> Result<TelemetrySummary, AppError>
{
    let state_root = state_directory(game_root);
    let mut summary = TelemetrySummary {
        pending_cleanup,
        ..TelemetrySummary::default()
    };
    load_import_telemetry(&state_root, &mut summary)?;
    load_journal_telemetry(&state_root, &mut summary)?;
    summary.recent_events.sort_by(|left, right| {
        right.created_unix
            .cmp(&left.created_unix)
            .then_with(|| left.title.cmp(&right.title))
    });
    summary.recent_events.truncate(EVENT_HISTORY_LIMIT);
    summary.mod_history.sort_by(|left, right| {
        right.last_seen_unix
            .cmp(&left.last_seen_unix)
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(summary);
}

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
impl SanAndreasModUi
{
    /// The merged name/summary/description/image for a mod, using the user
    /// overrides already loaded in `mod_meta` and the provider cache.
    pub(super) fn mod_display(&self, mod_id: &str) -> EffectiveDisplay
    {
        let Some(item) = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == mod_id)
        else
        {
            return EffectiveDisplay::default();
        };
        return effective_display(
            &state_directory(&self.game_root()),
            &item.config,
            self.display_records.get(mod_id),
            self.mod_meta.get(mod_id),
        );
    }

    pub(super) fn profile_label(&self, profile: &str) -> String
    {
        if let Some(selected) = self
            .state
            .selected_profile
            .as_ref()
            .filter(|selected| selected.name == profile)
        {
            return profile_label(selected);
        }
        return self
            .state
            .profile_displays
            .get(profile)
            .and_then(|display| display.title.as_deref())
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| humanize_mod_name(profile));
    }

    /// The owner's profile title, with the stable id in parentheses when the
    /// two differ, so the picker reads as the actual profile name while still
    /// naming the id on disk.
    pub(super) fn profile_choice_label(&self, profile: &str) -> String
    {
        let label = self.profile_label(profile);
        let label = label.trim();
        if label.is_empty() || label.eq_ignore_ascii_case(profile)
        {
            return profile.to_string();
        }

        return format!("{label} ({profile})");
    }

    pub(super) fn profile_description(&self, profile: &str) -> Option<&str>
    {
        return self
            .state
            .profile_displays
            .get(profile)
            .and_then(|display| display.description.as_deref())
            .map(str::trim)
            .filter(|description| !description.is_empty());
    }
}
/// The UI reads a log file up to 64 MiB and renders milliseconds as seconds.
const MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;
const MILLIS_PER_SECOND: u64 = 1000;

fn load_import_telemetry(
    state_root: &Path,
    summary: &mut TelemetrySummary,
) -> Result<(), AppError>
{
    let library_root = state_root.join("library");
    if !library_root.exists()
    {
        return Ok(());
    }
    for entry in fs::read_dir(library_root)?
    {
        let manifest = entry?.path().join("import.json");
        if !manifest.exists()
        {
            continue;
        }
        let import = read_import_manifest(&manifest)?;
        summary.imports += 1;
        let id = if import.id.is_empty() {
            "imported mod".to_string()
        } else {
            import.id
        };
        let created_unix = import.imported_unix;
        let operations = import.operation_count;
        upsert_mod_telemetry(summary, &id, |mod_row| {
            mod_row.imports += 1;
            mod_row.copied_files += operations;
            mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
        });
        summary.recent_events.push(TelemetryEvent {
            created_unix,
            kind: "import".to_string(),
            title: id,
            detail: format!(
                "{} entries, {} operations",
                import.entry_count, import.operation_count
            ),
        });
    }
    return Ok(());
}

fn load_journal_telemetry(
    state_root: &Path,
    summary: &mut TelemetrySummary,
) -> Result<(), AppError>
{
    let journals_root = state_root.join("journals");
    if !journals_root.exists()
    {
        return Ok(());
    }
    for entry in fs::read_dir(journals_root)?
    {
        let path = entry?.path();
        if !path.is_file()
        {
            continue;
        }
        // Journals are `key=value` lines, one per installed file; cap the read so
        // a corrupt/oversized journal can't blow up telemetry aggregation.
        let text = read_capped(&path, MAX_LOG_BYTES)?;
        summary.journals += 1;
        let mode = telemetry_line_value(TelemetryLineKey { text: &text, key: "mode" }).unwrap_or_default();
        let created_unix = telemetry_line_value(TelemetryLineKey { text: &text, key: "created_unix" })
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let title = journal_title(&text, &path);
        if mode == "ephemeral-run"
        {
            let outcome = read_run_outcome_for_journal(state_root, &path);
            if outcome
                .as_ref()
                .map(|record| record.result == RUN_RESULT_LAUNCH_FAILED)
                .unwrap_or(false)
            {
                // A launch that never started was rolled back: count it as a
                // failed launch, not a run, and leave its undone file operations
                // out of the aggregates.
                summary.failed_launches += 1;
                summary.recent_events.push(TelemetryEvent {
                    created_unix,
                    kind: "launch failed".to_string(),
                    title,
                    detail: launch_failed_detail(outcome.as_ref()),
                });
                continue;
            }
            summary.run_journals += 1;
            add_run_mod_telemetry(summary, &text, created_unix);
            accumulate_journal_file_counts(summary, &text);
            summary.recent_events.push(TelemetryEvent {
                created_unix,
                kind: "run".to_string(),
                title,
                detail: run_event_detail(&text, outcome.as_ref()),
            });
        }
        else
        {
            summary.install_journals += 1;
            add_install_mod_telemetry(summary, &text, created_unix);
            accumulate_journal_file_counts(summary, &text);
            summary.recent_events.push(TelemetryEvent {
                created_unix,
                kind: "install".to_string(),
                title,
                detail: journal_event_detail(&text),
            });
        }
    }
    return Ok(());
}

fn journal_title(text: &str, path: &Path) -> String
{
    return telemetry_line_value(TelemetryLineKey { text, key: "profile" })
        .or_else(|| telemetry_line_value(TelemetryLineKey { text, key: "package_id" }))
        .unwrap_or_else(|| file_name(&path.display().to_string()).to_string());
}

fn launch_failed_detail(outcome: Option<&RunOutcome>) -> String
{
    return match outcome
    {
        Some(record) if !record.launch_args.is_empty() => {
            format!(
                "launch never started (args: {})",
                record.launch_args.join(" ")
            )
        }
        _ => "launch never started".to_string(),
    };
}

fn add_run_mod_telemetry(summary: &mut TelemetrySummary, text: &str, created_unix: u64)
{
    let mut current_mod = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("profile_mod=")
        {
            let id = value
                .split('|')
                .next()
                .map(unescape_value)
                .unwrap_or_default();
            upsert_mod_telemetry(summary, &id, |mod_row| {
                mod_row.runs += 1;
                mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
            });
            current_mod = Some(id);
            continue;
        }
        let Some(id) = current_mod.as_deref() else {
            continue;
        };
        if line.starts_with("copy=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.copied_files += 1);
        }
        else if line.starts_with("backup=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.overwritten_files += 1);
        }
        else if line.starts_with("missing_source=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.missing_sources += 1);
        }
        else if line.starts_with("blocked_bootstrap=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.blocked_bootstrap += 1);
        }
    }
}

fn accumulate_journal_file_counts(summary: &mut TelemetrySummary, text: &str)
{
    summary.copied_files += line_count(TelemetryLinePattern { text, pattern: "copy=" });
    summary.new_files += line_count(TelemetryLinePattern { text, pattern: "new=" });
    summary.overwritten_files += line_count(TelemetryLinePattern { text, pattern: "backup=" });
    summary.blocked_bootstrap += line_count(TelemetryLinePattern { text, pattern: "blocked_bootstrap=" });
    summary.missing_sources += line_count(TelemetryLinePattern { text, pattern: "missing_source=" });
}

/// Append the recorded exit status and duration to a run's event detail, when an
/// outcome was captured. Runs launched before outcome tracking (or from another
/// manager session) simply show the file-operation summary.
fn run_event_detail(text: &str, outcome: Option<&RunOutcome>) -> String
{
    let base = journal_event_detail(text);
    return match outcome
    {
        Some(record) => format!("{base}; {}", outcome_status_phrase(record)),
        None => base,
    };
}

fn add_install_mod_telemetry(summary: &mut TelemetrySummary, text: &str, created_unix: u64)
{
    let Some(package_id) = telemetry_line_value(TelemetryLineKey { text, key: "package_id" }) else {
        return;
    };
    let copies = line_count(TelemetryLinePattern { text, pattern: "copy=" });
    let backups = line_count(TelemetryLinePattern { text, pattern: "backup=" });
    let missing = line_count(TelemetryLinePattern { text, pattern: "missing_source=" });
    let blocked = line_count(TelemetryLinePattern { text, pattern: "blocked_bootstrap=" });
    upsert_mod_telemetry(summary, &package_id, |mod_row| {
        mod_row.installs += 1;
        mod_row.copied_files += copies;
        mod_row.overwritten_files += backups;
        mod_row.missing_sources += missing;
        mod_row.blocked_bootstrap += blocked;
        mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
    });
}

/// A short human phrase for a run's exit status and duration, e.g.
/// "exited 0 after 42s" or "exited with code 3 after 5s".
fn outcome_status_phrase(outcome: &RunOutcome) -> String
{
    let status = match (outcome.result.as_str(), outcome.exit_code) {
        (RUN_RESULT_SUCCESS, _) => "exited 0".to_string(),
        (_, Some(code)) => format!("exited with code {code}"),
        (_, None) => "exit status unknown".to_string(),
    };
    return match outcome.duration_ms
    {
        Some(ms) => format!("{status} after {}s", ms / MILLIS_PER_SECOND),
        None => status,
    };
}

pub(super) fn export_telemetry_summary(
    game_root: &Path,
    summary: &TelemetrySummary,
) -> Result<PathBuf, AppError>
{
    let export_dir = state_directory(game_root).join("telemetry");
    fs::create_dir_all(&export_dir)?;
    let path = export_dir.join(format!("telemetry-{}.json", unix_now()));
    let mut file = fs::File::create(&path)?;
    writeln!(file, "{{")?;
    writeln!(file, "  \"version\": 1,")?;
    writeln!(file, "  \"exported_unix\": {},", unix_now())?;
    writeln!(file, "  \"summary\": {{")?;
    writeln!(file, "    \"imports\": {},", summary.imports)?;
    writeln!(file, "    \"journals\": {},", summary.journals)?;
    writeln!(file, "    \"runs\": {},", summary.run_journals)?;
    writeln!(
        file,
        "    \"failed_launches\": {},",
        summary.failed_launches
    )?;
    writeln!(file, "    \"installs\": {},", summary.install_journals)?;
    writeln!(file, "    \"copied_files\": {},", summary.copied_files)?;
    writeln!(file, "    \"new_files\": {},", summary.new_files)?;
    writeln!(
        file,
        "    \"overwritten_files\": {},",
        summary.overwritten_files
    )?;
    writeln!(
        file,
        "    \"blocked_bootstrap\": {},",
        summary.blocked_bootstrap
    )?;
    writeln!(
        file,
        "    \"missing_sources\": {},",
        summary.missing_sources
    )?;
    writeln!(file, "    \"pending_cleanup\": {}", summary.pending_cleanup)?;
    writeln!(file, "  }},")?;
    write_mod_history_json(&mut file, &summary.mod_history)?;
    writeln!(file, ",")?;
    write_recent_events_json(&mut file, &summary.recent_events)?;
    writeln!(file)?;
    writeln!(file, "}}")?;
    return Ok(path);
}

fn write_mod_history_json(file: &mut fs::File, rows: &[ModTelemetry]) -> Result<(), AppError>
{
    writeln!(file, "  \"mods\": [")?;
    for (idx, row) in rows.iter().enumerate()
    {
        writeln!(file, "    {{")?;
        writeln!(file, "      \"id\": \"{}\",", json_escape(&row.id))?;
        writeln!(file, "      \"imports\": {},", row.imports)?;
        writeln!(file, "      \"runs\": {},", row.runs)?;
        writeln!(file, "      \"installs\": {},", row.installs)?;
        writeln!(file, "      \"copied_files\": {},", row.copied_files)?;
        writeln!(
            file,
            "      \"overwritten_files\": {},",
            row.overwritten_files
        )?;
        writeln!(file, "      \"missing_sources\": {},", row.missing_sources)?;
        writeln!(
            file,
            "      \"blocked_bootstrap\": {},",
            row.blocked_bootstrap
        )?;
        writeln!(file, "      \"last_seen_unix\": {}", row.last_seen_unix)?;
        write!(file, "    }}")?;
        if idx + 1 == rows.len()
        {
            writeln!(file)?;
        }
        else
        {
            writeln!(file, ",")?;
        }
    }
    write!(file, "  ]")?;
    return Ok(());
}

struct TelemetryLinePattern<'a>
{
    text: &'a str,
    pattern: &'a str,
}

fn write_recent_events_json(
    file: &mut fs::File,
    events: &[TelemetryEvent],
) -> Result<(), AppError>
{
    writeln!(file, "  \"events\": [")?;
    for (idx, event) in events.iter().enumerate()
    {
        writeln!(file, "    {{")?;
        writeln!(file, "      \"created_unix\": {},", event.created_unix)?;
        writeln!(file, "      \"kind\": \"{}\",", json_escape(&event.kind))?;
        writeln!(file, "      \"title\": \"{}\",", json_escape(&event.title))?;
        writeln!(file, "      \"detail\": \"{}\"", json_escape(&event.detail))?;
        write!(file, "    }}")?;
        if idx + 1 == events.len()
        {
            writeln!(file)?;
        }
        else
        {
            writeln!(file, ",")?;
        }
    }
    write!(file, "  ]")?;
    return Ok(());
}

struct TelemetryLineKey<'a>
{
    text: &'a str,
    key: &'a str,
}

fn upsert_mod_telemetry(
    summary: &mut TelemetrySummary,
    id: &str,
    update: impl FnOnce(&mut ModTelemetry),
)
{
    if let Some(row) = summary.mod_history.iter_mut().find(|row| row.id == id)
    {
        update(row);
        return;
    }
    let mut row = ModTelemetry {
        id: id.to_string(),
        ..ModTelemetry::default()
    };
    update(&mut row);
    summary.mod_history.push(row);
}

fn journal_event_detail(text: &str) -> String
{
    let copies = line_count(TelemetryLinePattern { text, pattern: "copy=" });
    let new_files = line_count(TelemetryLinePattern { text, pattern: "new=" });
    let backups = line_count(TelemetryLinePattern { text, pattern: "backup=" });
    let blocked = line_count(TelemetryLinePattern { text, pattern: "blocked_bootstrap=" });
    let missing = line_count(TelemetryLinePattern { text, pattern: "missing_source=" });
    return format!(
        "{copies} copied, {new_files} new, {backups} overwritten, {blocked} blocked, {missing} missing"
    );
}

fn line_count(pattern: TelemetryLinePattern<'_>) -> usize
{
    let text = pattern.text;
    let prefix = pattern.pattern;
    return text.lines().filter(|line| line.starts_with(prefix)).count();
}

fn telemetry_line_value(query: TelemetryLineKey<'_>) -> Option<String>
{
    let text = query.text;
    let key = query.key;
    let prefix = format!("{key}=");
    return text.lines()
        .find_map(|line| line.strip_prefix(&prefix).map(unescape_value));
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::{export_telemetry_summary, load_telemetry_summary};
    use crate::prelude::*;

/// Fixture values: the UI summary under judgment is what these name.
const SAMPLE_EVENT_COUNT: usize = 2;
const SAMPLE_COPIED_FILES: usize = 3;



    #[test]
    fn explicit_game_root_wins_over_saved_then_default()
    {
        use crate::ui::preferences::UiPreferences;
        use crate::ui::san_andreas_mod_ui::resolve_initial_game_root;
        let saved = UiPreferences {
            game_root: "S:/saved".to_string(),
            ..UiPreferences::default()
        };
        // An explicit CLI folder always wins.
        assert_eq!(
            resolve_initial_game_root(Some(PathBuf::from("C:/explicit")), &saved),
            PathBuf::from("C:/explicit")
        );
        // With no CLI folder, the last-used folder is restored.
        assert_eq!(
            resolve_initial_game_root(None, &saved),
            PathBuf::from("S:/saved")
        );
        // With neither, fall back to the auto-detected default.
        assert_eq!(
            resolve_initial_game_root(None, &UiPreferences::default()),
            crate::settings::default_game_root()
        );
    }

    #[test]
    fn telemetry_summary_aggregates_imports_and_journals()
    {
        let game_root = test_root("telemetry_summary");
        let state_root = state_directory(&game_root);
        let import_root = state_root.join("library").join("test_mod");
        let journals_root = state_root.join("journals");
        fs::create_dir_all(&import_root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&journals_root).fixture("the test fixture is created before this assertion reads it");
        fs::write(
            import_root.join("import.json"),
            concat!(
                "{\n",
                "  \"version\": 1,\n",
                "  \"id\": \"test_mod\",\n",
                "  \"imported_unix\": 100,\n",
                "  \"entry_count\": 5,\n",
                "  \"operation_count\": 2\n",
                "}\n"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        fs::write(
            journals_root.join("run-default-200.journal"),
            concat!(
                "version=1\n",
                "txid=run-default-200\n",
                "profile=default\n",
                "mode=ephemeral-run\n",
                "created_unix=200\n",
                "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
                "new=CLEO/test.cs\n",
                "backup=data/file.dat|backup/file.dat|fnv64:1\n",
                "copy=src|dst|fnv64:2\n",
                "missing_source=missing\n"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");

        let summary = load_telemetry_summary(&game_root, 1).fixture("the test fixture is created before this assertion reads it");

        assert_eq!(summary.imports, 1);
        assert_eq!(summary.journals, 1);
        assert_eq!(summary.run_journals, 1);
        assert_eq!(summary.copied_files, 1);
        assert_eq!(summary.new_files, 1);
        assert_eq!(summary.overwritten_files, 1);
        assert_eq!(summary.missing_sources, 1);
        assert_eq!(summary.pending_cleanup, 1);
        assert_eq!(summary.recent_events.len(), SAMPLE_EVENT_COUNT);
        assert_eq!(summary.recent_events[0].kind, "run");
        assert_eq!(summary.mod_history.len(), 1);
        assert_eq!(summary.mod_history[0].id, "test_mod");
        assert_eq!(summary.mod_history[0].imports, 1);
        assert_eq!(summary.mod_history[0].runs, 1);
        assert_eq!(summary.mod_history[0].copied_files, SAMPLE_COPIED_FILES);
        assert_eq!(summary.mod_history[0].overwritten_files, 1);
        assert_eq!(summary.mod_history[0].missing_sources, 1);
        let export = export_telemetry_summary(&game_root, &summary).fixture("the test fixture is created before this assertion reads it");
        let export_text = fs::read_to_string(export).fixture("the test fixture is created before this assertion reads it");
        assert!(export_text.contains("\"mods\""));
        assert!(export_text.contains("\"events\""));
        assert!(export_text.contains("test_mod"));
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn launch_failed_outcome_counts_as_failed_launch_not_run()
    {
        let game_root = test_root("telemetry_failed_launch");
        let state_root = state_directory(&game_root);
        fs::create_dir_all(state_root.join("journals")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(state_root.join("outcomes")).fixture("the test fixture is created before this assertion reads it");
        fs::write(
            state_root.join("journals").join("run-default-300.journal"),
            concat!(
                "version=1\n",
                "profile=default\n",
                "mode=ephemeral-run\n",
                "created_unix=300\n",
                "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
                "new=CLEO/test.cs\n"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        fs::write(
            state_root.join("outcomes").join("run-default-300.json"),
            r#"{"version":1,"txid":"run-default-300","profile":"default","result":"launch_failed","exit_code":null,"duration_ms":0,"launch_args":["-w"],"started_unix":300,"finished_unix":300}"#,
        )
        .fixture("the test fixture is created before this assertion reads it");

        let summary = load_telemetry_summary(&game_root, 0).fixture("the test fixture is created before this assertion reads it");

        assert_eq!(summary.failed_launches, 1);
        assert_eq!(summary.run_journals, 0);
        // A rolled-back launch must not inflate file aggregates or per-mod runs.
        assert_eq!(summary.new_files, 0);
        assert!(summary.mod_history.is_empty());
        assert!(
            summary.recent_events.iter().any(
                |event| event.kind == "launch failed" && event.detail.contains("never started")
            )
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn successful_run_outcome_enriches_event_detail_with_exit_and_duration()
    {
        let game_root = test_root("telemetry_run_detail");
        let state_root = state_directory(&game_root);
        fs::create_dir_all(state_root.join("journals")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(state_root.join("outcomes")).fixture("the test fixture is created before this assertion reads it");
        fs::write(
            state_root.join("journals").join("run-default-400.journal"),
            concat!(
                "version=1\n",
                "profile=default\n",
                "mode=ephemeral-run\n",
                "created_unix=400\n",
                "profile_mod=test_mod|100|mods/test_mod/mod.json\n",
                "copy=src|dst|fnv64:1\n"
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        fs::write(
            state_root.join("outcomes").join("run-default-400.json"),
            r#"{"version":1,"txid":"run-default-400","profile":"default","result":"success","exit_code":0,"duration_ms":42000,"launch_args":[],"started_unix":400,"finished_unix":442}"#,
        )
        .fixture("the test fixture is created before this assertion reads it");

        let summary = load_telemetry_summary(&game_root, 0).fixture("the test fixture is created before this assertion reads it");

        assert_eq!(summary.run_journals, 1);
        assert_eq!(summary.failed_launches, 0);
        let run_event = summary
            .recent_events
            .iter()
            .find(|event| event.kind == "run")
            .fixture("run event present");
        assert!(
            run_event.detail.contains("exited 0 after 42s"),
            "detail was: {}",
            run_event.detail
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
}
