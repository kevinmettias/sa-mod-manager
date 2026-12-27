//! What a package says about the saves of its game.


/// Where a package's game keeps its saves and which files are saves, declared
/// by the `saves` capability. Matching rules the host understands: a suffix
/// list (`.sv7`) and prefix-plus-digits names (`slot7`, like `sgta5` saves).
///
/// The spec does not say itself whether a file is a save: its strategy may
/// leave that to a package plugin. `capabilities::SaveMatcher` resolves the
/// strategy and answers.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SaveSpec
{
    /// Save strategy this policy executes (declared in `saves.toml`);
    /// execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub strategy: Option<crate::strategies::SaveStrategy>,
    /// The plugin that executes a custom strategy, from the package these rules
    /// were resolved for. Another package may use the same strategy id for a
    /// plugin of its own.
    pub strategy_plugin: Option<crate::package_store::ExternalPluginSpec>,
    pub documents_folders: Vec<Vec<String>>,
    /// Documents-relative folders that belong to one variant alone, searched
    /// first for that variant and never for another.
    pub variant_documents_folders: Vec<(String, Vec<Vec<String>>)>,
    pub local_app_data_folder: Option<Vec<String>>,
    pub steam_app_id: Option<String>,
    pub suffixes: Vec<String>,
    pub digit_prefixes: Vec<String>,
    /// Prefix and trailing suffix around a numeric slot (`gtasasf` + `.b`).
    pub digit_prefix_suffixes: Vec<(String, String)>,
    pub snapshot_extra_files: Vec<String>,
    /// Single-segment file name patterns with one `*` wildcard
    /// (`settings*.set`).
    pub snapshot_extra_patterns: Vec<String>,
    /// Directory segment names whose whole subtree a snapshot keeps
    /// (`profiles` keeps `Profiles/<id>/...`).
    pub snapshot_directories: Vec<String>,
    /// File names a snapshot never includes, even when a broader rule matches.
    pub snapshot_exclude_files: Vec<String>,
    /// Single-segment file name patterns a snapshot never includes.
    pub snapshot_exclude_patterns: Vec<String>,
    /// Game-tree-relative folders where the game or its script runtime writes
    /// player data during play; an environment rebuild carries them forward.
    pub game_tree_user_data_folders: Vec<String>,
    pub recursive: bool,
}
