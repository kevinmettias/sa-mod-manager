//! Text-field buffers behind every form in the window: import, profiles, saves, profile patches, presets and `OpenIV` packages.

/// The saves panel's form: the search query, the default save policy fields,
/// and the name for a new save set snapshotted from the live saves.
pub(crate) struct SaveInputs
{
    pub(crate) query: String,
    pub(crate) mode: String,
    pub(crate) root_input: String,
    pub(crate) backup_dir_input: String,
    pub(crate) retention_input: String,
    pub(crate) new_set: String,
}

/// The profile-patch editor's form: a game-relative target and one operation
/// with its operation-specific arguments.
pub(crate) struct ProfilePatchInputs
{
    pub(crate) target: String,
    pub(crate) operation: String,
    pub(crate) match_text: String,
    pub(crate) line: String,
    pub(crate) key: String,
    pub(crate) value: String,
    pub(crate) section: String,
}

/// Profile management form: create, copy, rename, bind a launch variant, and
/// adopt detected folders into a profile.
pub(crate) struct ProfileInputs
{
    pub(crate) new: String,
    pub(crate) copy: String,
    pub(crate) rename: String,
    pub(crate) variant: String,
    pub(crate) adopt: String,
}

/// Preset remix form (Play panel): a deployed config target, the losing
/// provider to take settings from, optional comma-separated selectors, and a
/// `preset mix-plan` recipe file.
pub(crate) struct PresetInputs
{
    pub(crate) target: String,
    pub(crate) from: String,
    pub(crate) only: String,
    pub(crate) plan: String,
}

/// OpenIV package builder form: chosen mod, target archive, destination
/// folder inside it, and whether non-content files are included.
pub(crate) struct ToolPackageInputs
{
    pub(crate) mod_id: String,
    pub(crate) archive: String,
    pub(crate) destination: String,
    pub(crate) all_files: bool,
}

/// What is typed as the folder of another game. It is opened when the user says so:
/// half a path is no game's folder.
#[derive(Default)]
pub(crate) struct TypedFolder
{
    /// Nothing as long as the field shows the open game's folder.
    pub(crate) text: Option<String>,
    /// Why it could not be opened, until the text changes.
    pub(crate) refused: Option<String>,
}

pub(crate) struct UiInputs
{
    /// The folder of the open game.
    pub(crate) game_root: String,
    pub(crate) typed_folder: TypedFolder,
    /// Selected launch variant (`iv-ce`, `eflc`, ...); empty means the install default.
    pub(crate) variant: String,
    pub(crate) import_path: String,
    pub(crate) deep_inspect: bool,
    /// Archive password for encrypted packages; held only in memory and never
    /// saved, logged, or put on a command line the manager persists.
    pub(crate) archive_password: String,
    /// Import every detected option group instead of skipping optional folders.
    pub(crate) include_all_options: bool,
    pub(crate) profiles: ProfileInputs,
    pub(crate) launch_args: String,
    pub(crate) launch_executable: String,
    pub(crate) save: SaveInputs,
    pub(crate) adopt_activate: bool,
    /// Merge detected folders into an existing profile instead of requiring a
    /// new one (the CLI's `adopt --merge`).
    pub(crate) adopt_merge: bool,
    pub(crate) skip_pattern: String,
    pub(crate) ignore_pattern: String,
    /// Game-relative target for a folder linked as a development package.
    pub(crate) dev_link_target: String,
    /// Provider and optional format for linking an external save artifact.
    pub(crate) artifact_provider: String,
    pub(crate) artifact_format: String,
    pub(crate) winner_pattern: String,
    pub(crate) winner_mod: String,
    /// Profile-patch editor: target path, operation and its arguments.
    pub(crate) patch: ProfilePatchInputs,
    pub(crate) preset: PresetInputs,
    pub(crate) tool_package: ToolPackageInputs,
}
