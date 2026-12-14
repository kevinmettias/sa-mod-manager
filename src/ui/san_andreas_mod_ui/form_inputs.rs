//! Text-field buffers behind every form in the window: import, profiles, saves, profile patches, presets and `OpenIV` packages.

/// The saves panel's form: the search query, the default save policy fields,
/// and the name for a new save set snapshotted from the live saves.
pub(in crate::ui) struct SaveInputs
{
    pub(in crate::ui) query: String,
    pub(in crate::ui) mode: String,
    pub(in crate::ui) root_input: String,
    pub(in crate::ui) backup_dir_input: String,
    pub(in crate::ui) retention_input: String,
    pub(in crate::ui) new_set: String,
}

/// The profile-patch editor's form: a game-relative target and one operation
/// with its operation-specific arguments.
pub(in crate::ui) struct ProfilePatchInputs
{
    pub(in crate::ui) target: String,
    pub(in crate::ui) operation: String,
    pub(in crate::ui) match_text: String,
    pub(in crate::ui) line: String,
    pub(in crate::ui) key: String,
    pub(in crate::ui) value: String,
    pub(in crate::ui) section: String,
}

/// Profile management form: create, copy, rename, bind a launch variant, and
/// adopt detected folders into a profile.
pub(in crate::ui) struct ProfileInputs
{
    pub(in crate::ui) new: String,
    pub(in crate::ui) copy: String,
    pub(in crate::ui) rename: String,
    pub(in crate::ui) variant: String,
    pub(in crate::ui) adopt: String,
}

/// Preset remix form (Play panel): a deployed config target, the losing
/// provider to take settings from, optional comma-separated selectors, and a
/// `preset mix-plan` recipe file.
pub(in crate::ui) struct PresetInputs
{
    pub(in crate::ui) target: String,
    pub(in crate::ui) from: String,
    pub(in crate::ui) only: String,
    pub(in crate::ui) plan: String,
}

/// OpenIV package builder form (GTA IV): chosen mod, target .rpf, destination
/// folder inside it, and whether non-content files are included.
pub(in crate::ui) struct OivInputs
{
    pub(in crate::ui) mod_id: String,
    pub(in crate::ui) archive: String,
    pub(in crate::ui) destination: String,
    pub(in crate::ui) all_files: bool,
}

pub(in crate::ui) struct UiInputs
{
    pub(in crate::ui) game_root: String,
    /// Selected launch variant (`iv-ce`, `eflc`, ...); empty means the install default.
    pub(in crate::ui) variant: String,
    pub(in crate::ui) import_path: String,
    pub(in crate::ui) deep_inspect: bool,
    /// Archive password for encrypted packages; held only in memory and never
    /// saved, logged, or put on a command line the manager persists.
    pub(in crate::ui) archive_password: String,
    /// Import every detected option group instead of skipping optional folders.
    pub(in crate::ui) include_all_options: bool,
    pub(in crate::ui) profiles: ProfileInputs,
    pub(in crate::ui) launch_args: String,
    pub(in crate::ui) launch_executable: String,
    pub(in crate::ui) save: SaveInputs,
    pub(in crate::ui) adopt_activate: bool,
    /// Merge detected folders into an existing profile instead of requiring a
    /// new one (the CLI's `adopt --merge`).
    pub(in crate::ui) adopt_merge: bool,
    pub(in crate::ui) skip_pattern: String,
    pub(in crate::ui) ignore_pattern: String,
    /// Game-relative target for a folder linked as a development package.
    pub(in crate::ui) dev_link_target: String,
    /// Provider and optional format for linking an external save artifact.
    pub(in crate::ui) artifact_provider: String,
    pub(in crate::ui) artifact_format: String,
    pub(in crate::ui) winner_pattern: String,
    pub(in crate::ui) winner_mod: String,
    /// Profile-patch editor: target path, operation and its arguments.
    pub(in crate::ui) patch: ProfilePatchInputs,
    pub(in crate::ui) preset: PresetInputs,
    pub(in crate::ui) oiv: OivInputs,
}
