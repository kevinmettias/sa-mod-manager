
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
