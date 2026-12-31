use eframe::egui;
use crate::prelude::*;

use super::preferences::UiPreferences;
use super::state::{ThumbnailCache, UiState, UiTab};

mod form_inputs;
mod coming_forward;
mod mod_details;
mod list_filters;
mod library_panel;
mod content_view;
mod file_tree;
mod managed_launch;
mod save_panel;
mod save_editor;
mod apply_review;
mod leaving;
mod save_marks;
mod save_protection;
mod save_history;
mod save_since;
mod shared_files;
mod steam_panel;
mod save_titles;
mod saved_spots;
mod known_saves;
mod save_source;
mod panel_load;
mod profile_check;
pub(crate) mod crash_watch;
mod health_check;
mod completion_panel;
mod area_part;
mod beside_game;
mod game_icons;
mod graphics_memory;
mod coast;
mod map_closed;
mod map_overlays;
mod turf_border;
mod map_panel;
mod other_lands;
mod outlined_area;
mod map_camera;
mod map_enlarged;
mod map_look;
mod map_picture;
mod map_pins;
mod map_route;
mod ground_thumbnails;
mod land_area;
mod map_satellite;
mod flight;
mod remembered_views;
mod map_textures;
mod map_tiles;
mod phone_map;
mod phone_headless;
mod packed_picture;
mod window_capture;
mod windowless;
mod profile_panel;
mod panel_summaries;
mod update_panel;
mod confirmation;
mod background_task;
mod game_runs;
mod readme_proposal;
mod import_tray;
mod loader_ladder;
mod telemetry;
mod startup;
mod state_reload;
mod action_status;
mod frame_update;
mod finder_panel;
mod save_watch;
mod lookout;
mod beat;
mod opening;
mod game_art;
mod game_shelf;
mod steam_handoff;
mod open_game;
mod resolved_game;
mod game_watch;
mod cut_off_play;
mod play_sessions;
mod program_icon;
mod display_labels;
mod bytes_panel;
mod memory_panel;
mod own_thread;
mod venue_goods;

pub(super) use self::form_inputs::{SaveInputs, ProfilePatchInputs, ProfileInputs, PresetInputs, ToolPackageInputs, TypedFolder, UiInputs};
pub(super) use self::mod_details::{FileChoice, ModDetailsTab, ModDetailsEdits, ModDetailsView};
pub(super) use self::list_filters::{ModStatusFilter, UiFilters};
pub(super) use self::library_panel::{LibraryEntry, LibraryPanelState, LibrarySide};
pub(super) use self::content_view::{UiContentView, UiUpdateBadge};
pub(super) use self::file_tree::{Branch, FileOrder, FileWish, ListedFiles, TreeRow};
pub(super) use self::managed_launch::{ManagedBackend, NativeLaunchSettings, ManagedLaunchRequest, ManagedLaunchOutcome, ManagedLaunchReport, LaunchState};
pub(super) use self::save_panel::{LaunchSaveSet, VaultBackend, PendingVaultChoice, SavePanelState};
pub(super) use self::save_editor::{
    ComparedSave, EditReview, FieldDifference, RawSought, RawTreeLine, SaveCandidate, SaveComparison, SaveEditorLoaded, SaveEditorPackage,
    SaveEditorRow, SaveEditorState, SaveEditorTab, StagedEdits, WaitingSave,
};
pub(super) use self::completion_panel::{CardOrder, Checklist, ChecklistFilter, ChecklistGrouping, CompletionPanelState, KnownPlace};
pub(super) use self::venue_goods::{OpenVenue, VenueGoods, worth_a_visit};
#[cfg(test)]
pub(super) use self::venue_goods::tests::shops;
#[cfg(test)]
pub(super) use self::completion_panel::fixture_checklist;
pub(super) use self::apply_review::{ApplyReview, ReviewFrom, ReviewRow, edited_rows};
pub(super) use self::leaving::{Leaving, LeavingState};
pub(super) use self::save_marks::{MarkWish, Wish, WrittenMarks};
pub(super) use self::save_protection::SaveProtection;
pub(super) use self::save_history::HistoryPanelState;
pub(super) use self::save_since::{SinceBefore, SincePanelState};
pub(super) use self::steam_panel::{AwardFilter, AwardOrder, SteamPanelState};
#[cfg(test)]
pub(super) use self::game_watch::GameNow;
pub(super) use self::game_watch::GameWatch;
pub(super) use self::beat::BEAT_TOLERANCE;
pub(super) use self::finder_panel::FinderState;
pub(super) use self::save_titles::{SaveTitle, SaveTitles};
pub(super) use self::saved_spots::SavedSpots;
pub(super) use self::frame_update::TAB_KEYS;
pub(super) use self::bytes_panel::{BytesPanelState, BytesSide, COLUMNS, ManyRow, Offered, Preview, ScriptResult, SurveyedFile, TemplateRow, TypedInto, WIDEST_PICTURE, place_of};
pub(super) use self::memory_panel::{Connection, EntryDraft, KeeperAsk, MOST_LISTED, MemoryPanelState, PlaceAnswer, PlaceSide, ShownEntry, ShownMemory, ShownRemembered, shown_cell, KeyDraft, told_of_key};
pub(super) use self::game_icons::{GameIcon, GameIcons};
#[cfg(test)]
pub(super) use self::game_icons::context_with_icons;
pub(super) use self::area_part::AreaPart;
pub(super) use self::beside_game::BesideGameLook;
pub(super) use self::outlined_area::OutlinedArea;
pub(super) use self::map_closed::ClosedShape;
pub(super) use self::map_overlays::{TurfShape, UnseenGround, turf_color};
pub(super) use self::map_panel::{
    CardMenu, DistrictLabel, LiveMark, MapChanges, MapListing, MapPanelState, MapReading, MarkerKey, News, SessionView, ShownMap, ShownWay, VenueKind,
};
#[cfg(test)]
pub(super) use self::map_panel::{sample_doors, sample_sessions, sample_venues, tests::sample_map};
pub(super) use self::map_camera::{Glide, MapCamera};
pub(super) use self::map_look::MapLook;
pub(super) use self::land_area::{LandArea, LandShape};
pub(super) use self::map_satellite::{SatelliteView, painted_world};
pub(super) use self::flight::{Flown, GroundColors, HowHigh, SAME_PLACE, StillRows, StillView, VISIT_HIGH};
#[cfg(test)]
pub(super) use self::flight::{Flight, Pose};
pub use self::map_satellite::WorldAsked;
pub(super) use self::map_picture::{MapPicture, TILE_SIDE, WholeRows};
pub(super) use self::map_textures::MapTextures;
pub(super) use self::map_tiles::{TileBatch, TileInstance};
pub(super) use self::map_pins::PinBoard;
pub(super) use self::map_route::{MapRoute, NextTurn, RouteStop, StopOnWay, StopStanding, next_turn};
pub(super) use self::remembered_views::GameView;
pub(super) use self::save_source::{SaveLabel, SavePlace, SaveSource};
pub use self::phone_headless::{PHONE_MAP_STEP, PhoneMapRequest, PhoneMapSession};
pub use self::window_capture::{CaptureRequest, run_ui_capture};
pub(crate) use self::window_capture::GAME_MENU;
pub(super) use self::save_watch::SaveWatchState;
pub(super) use self::steam_handoff::{PlayAsked, SteamHandoff};
pub(super) use self::profile_panel::{ProfilePanelState, SwitchedMods};
pub(super) use self::panel_summaries::PanelSummaries;
pub(super) use self::update_panel::UpdatePanelState;
pub(super) use self::confirmation::{PendingConfirm, ConfirmAction};
pub(super) use self::background_task::{BackgroundTask, ImportEnd, TaskResult};
pub(super) use self::loader_ladder::{LadderRow, LoaderLadder, Meeting};
pub(super) use self::import_tray::{ImportTray, KnownPackage, PackageSide, ReadWish, RunningRead, TrayPackage, TrayStep};
pub(super) use self::game_runs::{ActiveRun, PendingRunRecord, PendingRunStatus};
pub(super) use self::readme_proposal::{ReadmeProposal, ReadmeProposalState};
pub(super) use self::telemetry::{TelemetrySummary, TelemetryEvent, ModTelemetry, PlayedRun, export_telemetry_summary};
pub(crate) use self::telemetry::load_telemetry_summary;
use self::opening::{GameRead, OpeningWindow};
pub(crate) use self::program_icon::with_program_icon;
pub(crate) use self::game_art::{ArtShelf, GameArt, fade_shape, paint_fade};
pub(crate) use self::game_shelf::{GameProgress, GameShelf, ShelfGame};
pub(crate) use self::other_lands::{Laid, Measured, OtherLands, SidePick};
pub(crate) use self::panel_load::PanelLoad;

/// A window size is a width and a height.
const WINDOW_DIMENSIONS: usize = 2;

pub(super) const ROW_HEIGHT: f32 = 28.0;

/// Who opened the manager window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiOpener
{
    /// Opened by hand: Play starts the game from the window.
    User,
    /// Opened from the Steam launch prompt to choose what to play. A game that
    /// the window started itself left Steam showing the game as running until
    /// the window closed. Play instead makes the selected profile active, and
    /// the launcher that Steam ran starts it, so Steam's session ends with the
    /// game. The window stays open beside it when the launcher gave its process
    /// id: then it was started outside of what Steam counts as the game.
    SteamPrompt { launcher: Option<u32> },
}

/// What the closed window asks of whoever opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiClosed
{
    /// Nothing: the window was closed.
    Done,
    /// Launch the active profile: Play in a window that had to close for it.
    PlayActiveProfile,
}

/// The Map tab as a command asks for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapOpening
{
    /// The save to show; without one the map follows the newest.
    pub save: Option<PathBuf>,
    /// The marker to go to, as `package:category:item`.
    pub marker: Option<String>,
}

pub fn run_ui(cli_game_root: Option<PathBuf>, opener: UiOpener, map: Option<MapOpening>) -> Result<UiClosed, AppError>
{
    crate::taskbar_identity::claim();
    let preferences = UiPreferences::load();
    let game_root = resolve_initial_game_root(cli_game_root, &preferences);
    let window_size = preferences.window_size();
    let options = eframe::NativeOptions {
        viewport: with_program_icon(egui::ViewportBuilder::default())
            .with_inner_size(window_size)
            .with_maximized(preferences.maximized)
            .with_min_inner_size(self::beside_game::LEAST_WHOLE),
        // Without a place of its own Windows puts each new window a step down
        // and to the right of the last one.
        centered: true,
        ..Default::default()
    };
    let comes_forward = !is_beside_a_starting_game(&opener, map.as_ref());
    let handoff = match opener
    {
        UiOpener::User => None,
        UiOpener::SteamPrompt { launcher } => Some(SteamHandoff::to(launcher, game_root.clone())),
    };
    let window_handoff = handoff.clone();
    let is_dark = preferences.dark_mode;
    let folder = game_root.clone();
    // It is read while the graphics start: both take their time.
    let game = GameRead::begin(game_root, preferences);
    let opened = crate::graphics::run_window("SA Mod Manager", &options, move |creation| {
        crate::theme::install(&creation.egui_ctx);
        let settle = Box::new(move |window: &mut ManagerWindow| {
            window.open_for_steam(window_handoff);
            if comes_forward
            {
                window.coming_forward = coming_forward::ComingForward::wanted();
            }
            if let Some(map) = map
            {
                window.open_map(map);
            }
        });
        return Box::new(OpeningWindow::new(game, &folder, is_dark, settle));
    });
    opened.map_err(|err| AppError::Tool(format!("failed to open UI: {err}")))?;
    if handoff.is_some_and(|handoff| handoff.is_play_requested())
    {
        return Ok(UiClosed::PlayActiveProfile);
    }
    return Ok(UiClosed::Done);
}

/// Whether the window opens on the map beside a game that its launcher is
/// starting: then the screen belongs to the game, and the window stays behind.
fn is_beside_a_starting_game(opener: &UiOpener, map: Option<&MapOpening>) -> bool
{
    return map.is_some() && matches!(opener, UiOpener::SteamPrompt { launcher: Some(_) });
}

impl ManagerWindow
{
    pub(super) fn open_map(&mut self, opening: MapOpening)
    {
        // The first look at a game drops a save picked before it.
        self.follow_open_game();
        if let Some(save) = opening.save
        {
            self.save_source.pick(save);
        }
        self.tab = UiTab::Map;
        if let Some(marker) = opening.marker
        {
            self.open_map_marker(marker);
        }
    }

    /// Open the Map tab on one marker, given as `package:category:item`.
    pub(super) fn open_map_marker(&mut self, link: String)
    {
        self.map_panel.follow_link(link);
        self.tab = UiTab::Map;
    }

    /// The same, and show in three dimensions what it looks like there.
    pub(super) fn visit_map_marker(&mut self, link: String)
    {
        self.map_panel.follow_link_there(link);
        self.tab = UiTab::Map;
    }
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

pub(super) struct ManagerWindow
{
    /// The small window beside a running game, which this one can be.
    pub(super) beside_game: self::beside_game::BesideGame,
    pub(super) phone_map: self::phone_map::PhoneMapState,
    pub(super) inputs: UiInputs,
    pub(super) selected_profile: String,
    /// The game folder `selected_profile` was chosen for. Another game opens
    /// with its own active profile, also when it has one of the same name.
    pub(super) profile_game: PathBuf,
    pub(super) status: String,
    pub(super) state: UiState,
    pub(super) tab: UiTab,
    pub(super) pending_journal: Option<PathBuf>,
    pub(super) pending_runs: Vec<PendingRunRecord>,
    pub(super) game_child: Option<std::process::Child>,
    /// Whether the game runs, whoever started it.
    pub(super) game_watch: GameWatch,
    pub(super) cut_off_watch: self::cut_off_play::CutOffWatch,
    pub(super) active_run: Option<ActiveRun>,
    pub(super) recovery_focus_applied: bool,
    pub(super) last_pending_watch: Instant,
    /// The packages on the Import page, and the downloads beside them.
    pub(super) import: ImportTray,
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
    /// The search over everything, which Ctrl+K opens.
    pub(super) finder: FinderState,
    /// What the game calls each save that a list shows.
    pub(super) save_titles: SaveTitles,
    pub(super) saved_spots: SavedSpots,
    /// The floating Save Editor window and its staged edits.
    pub(super) save_editor: SaveEditorState,
    /// Which saves may be changed.
    pub(super) protection: SaveProtection,
    /// The staged changes of a save as they are looked at before they are written.
    pub(super) apply_review: Option<ApplyReview>,
    pub(super) leaving: LeavingState,
    /// The open game as its package knows it.
    resolved: self::resolved_game::ResolvedGame,
    /// The Completion panel's checklist report and separate manual marks.
    pub(super) completion: CompletionPanelState,
    pub(super) bytes: BytesPanelState,
    pub(super) memory: MemoryPanelState,
    pub(super) steam: SteamPanelState,
    /// The Map view's loaded map, filters and camera.
    pub(super) map_panel: MapPanelState,
    /// The icons of the open game, which the map and the checklist draw.
    pub(super) game_icons: GameIcons,
    /// The pictures that Steam's library shows of the open game.
    pub(super) art: ArtShelf,
    /// Every game on this computer.
    pub(super) shelf: GameShelf,
    /// Which save the Completion and Map panels read.
    pub(super) save_source: SaveSource,
    /// Polls the live save root and object store for settled save writes.
    pub(super) save_watch: Option<SaveWatchState>,
    /// How soon the window is drawn again by itself.
    pub(super) beat: self::beat::Beat,
    /// Explicit acknowledgement that a provider without write isolation can
    /// modify existing base and mod-source files.
    pub(super) vfs_accept_writes: bool,
    /// Allow this launch to use a cloud-synced save root.
    pub(super) allow_cloud: bool,
    /// Whether the open profile is finished.
    pub(super) profile_check: self::profile_check::ProfileCheck,
    pub(super) task: Option<BackgroundTask>,
    pub(super) dark_mode: bool,
    /// Hints say only what a thing is called and how it stands.
    pub(super) short_hints: bool,
    /// Text inputs for the profile lifecycle actions (copy/rename destinations)
    /// and the launch-args editor, mirroring the CLI's profile verbs in the UI.

    /// In-progress per-profile install-root target edits, keyed by
    /// `<mod-id>#<root-source>` (mirrors `mod_root_edits`).
    pub(super) profile_panel: ProfilePanelState,
    /// Cached content/conflict index and active filter state for the selected profile.
    pub(super) content: UiContentView,
    /// ModLoader's own per-folder priorities, read alongside a content scan.
    pub(super) folder_priorities: Option<FolderLoaderPriorities>,
    /// Game-folder files under mod areas that no enabled mod owns (MO2's
    /// "overwrite"), computed during a content scan.
    pub(super) overwrite_files: Vec<String>,
    /// Summary of the last run's `modloader.log` (what ModLoader actually loaded
    /// or failed to), read alongside a content scan. `None` until scanned.
    pub(super) loader_log: Option<FolderLoaderLogSummary>,
    /// CLEO health for the installed game folder (blacklisted plugins, FXT key
    /// conflicts, per-script missing-plugin/capability issues), read alongside a
    /// content scan. `None` until scanned.
    pub(super) script_diagnostics: Option<ScriptDiagnostics>,
    /// What the last health check of this game found. `None` until one has ended.
    pub(super) doctor: Option<DoctorReport>,
    pub(super) health_check: self::health_check::HealthCheck,
    pub(super) crash_watch: self::crash_watch::CrashWatch,
    /// The finding that the Health page opens when it is drawn next, by its id.
    pub(super) asked_finding: Option<String>,
    /// Dependency id awaiting a second click before an explicit fetch.
    pub(super) pending_fetch: Option<String>,
    /// Last preset diff preview for the Play panel's remix form.
    pub(super) preset_diff: Option<PresetProfileDifference>,
    /// The profile's key=value configs, loaded on request by the remix form.
    /// The selected profile's per-mod conflict report (pairs and shared
    /// external-tool targets), loaded on request by the center panel's order
    /// tools (never recomputed per frame).
    pub(super) shared_files: self::shared_files::SharedFiles,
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
    pub(super) library: LibraryPanelState,
    /// User annotations (categories / color / note) keyed by mod id.
    pub(super) mod_meta: BTreeMap<String, ModMeta>,
    /// Provider presentation metadata (hosted/local names, summaries, pictures).
    pub(super) display_records: BTreeMap<String, ModDisplayRecord>,
    /// The game whose names were last looked at for older rules.
    pub(super) names_checked_for: Option<PathBuf>,
    pub(super) thumbnails: ThumbnailCache,
    /// Per-profile ModLoader priority overrides (folder → priority; 0 = disabled
    /// in ModLoader), applied to modloader.ini on demand.
    pub(super) priority_overrides: BTreeMap<String, i32>,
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
    /// A window that only takes a picture of itself remembers nothing.
    capture: Option<window_capture::WindowCapture>,
    /// The size of the window when it does not fill the screen.
    window_size: [f32; WINDOW_DIMENSIONS],
    /// Whether it fills the screen.
    is_maximized: bool,
    /// Whether it still has to come in front of the other windows.
    coming_forward: coming_forward::ComingForward,
    /// As this window found or wrote them last.
    kept_preferences: UiPreferences,
    /// How the map and the checklist of each game were left.
    views: remembered_views::RememberedViews,
}


#[cfg(test)]
mod tests;
