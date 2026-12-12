/// A window size is a width and a height.
const WINDOW_DIMENSIONS: usize = 2;
use crate::prelude::*;
use eframe::egui;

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
