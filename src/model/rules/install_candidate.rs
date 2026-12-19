use crate::prelude::*;

/// The typed placement strategy a detected candidate carries. Execution asks
/// this enum; `target_strategy` keeps the human-readable label for reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TargetStrategy
{
    GameRoot,
    GameRootOrModLoader,
    ModLoader,
    ModLoaderDataScript,
    ModLoaderContent,
    SameAsPlugin,
    ScriptsFolder,
    ModsFolder,
    Cleo,
    CleoText,
    CleoPlugin,
    CleoModules,
    CleoSaves,
    ArchiveFile,
    LooseContent,
    LooseOverlay,
    LoaderRoot,
    EngineRoot,
    EngineFolder,
    ReadmePlacement,
    ReadmeVeto,
    MirrorModLoader,
    MirrorCleo,
    MirrorRoot,
    PackageComponent,
    Other,
}

impl TargetStrategy
{
    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            TargetStrategy::GameRoot => "game root",
            TargetStrategy::GameRootOrModLoader => "game root or modloader/<mod>",
            TargetStrategy::ModLoader => "modloader/<mod>",
            TargetStrategy::ModLoaderDataScript => "modloader/<mod>/data/script",
            TargetStrategy::ModLoaderContent => "modloader content",
            TargetStrategy::SameAsPlugin => "same target as plugin",
            TargetStrategy::ScriptsFolder => "scripts folder",
            TargetStrategy::ModsFolder => "mods folder",
            TargetStrategy::Cleo => "CLEO or game root",
            TargetStrategy::CleoText => "CLEO/cleo_text",
            TargetStrategy::CleoPlugin => "CLEO/cleo_plugins",
            TargetStrategy::CleoModules => "CLEO/cleo_modules",
            TargetStrategy::CleoSaves => "CLEO/cleo_saves",
            TargetStrategy::ArchiveFile => "archive file",
            TargetStrategy::LooseContent => "loose content",
            TargetStrategy::LooseOverlay => "loose overlay",
            TargetStrategy::LoaderRoot => "loader root",
            TargetStrategy::EngineRoot => "engine root",
            TargetStrategy::EngineFolder => "engine folder",
            TargetStrategy::ReadmePlacement => "game directory (readme placement)",
            TargetStrategy::ReadmeVeto => "game directory (loader layout vetoed)",
            TargetStrategy::MirrorModLoader => "modloader",
            TargetStrategy::MirrorCleo => "cleo",
            TargetStrategy::MirrorRoot => ".",
            TargetStrategy::PackageComponent => "package component",
            TargetStrategy::Other => "",
        };
    }

    pub(crate) fn from_label(label: &str) -> Self
    {
        for strategy in Self::ALL
        {
            if strategy.label() == label
            {
                return strategy;
            }
        }
        return TargetStrategy::Other;
    }

    pub(crate) fn is_game_root(self) -> bool
    {
        return self == TargetStrategy::GameRoot;
    }

    /// Whether the strategy routes into the ModLoader tree.
    pub(crate) fn mentions_modloader(self) -> bool
    {
        return matches!(
            self,
            TargetStrategy::ModLoader
                | TargetStrategy::ModLoaderDataScript
                | TargetStrategy::ModLoaderContent
                | TargetStrategy::GameRootOrModLoader
                | TargetStrategy::MirrorModLoader
        );
    }
}

impl TargetStrategy
{
    const ALL: [TargetStrategy; 26] = [
        TargetStrategy::GameRoot,
        TargetStrategy::GameRootOrModLoader,
        TargetStrategy::ModLoader,
        TargetStrategy::ModLoaderDataScript,
        TargetStrategy::ModLoaderContent,
        TargetStrategy::SameAsPlugin,
        TargetStrategy::ScriptsFolder,
        TargetStrategy::ModsFolder,
        TargetStrategy::Cleo,
        TargetStrategy::CleoText,
        TargetStrategy::CleoPlugin,
        TargetStrategy::CleoModules,
        TargetStrategy::CleoSaves,
        TargetStrategy::ArchiveFile,
        TargetStrategy::LooseContent,
        TargetStrategy::LooseOverlay,
        TargetStrategy::LoaderRoot,
        TargetStrategy::EngineRoot,
        TargetStrategy::EngineFolder,
        TargetStrategy::ReadmePlacement,
        TargetStrategy::ReadmeVeto,
        TargetStrategy::MirrorModLoader,
        TargetStrategy::MirrorCleo,
        TargetStrategy::MirrorRoot,
        TargetStrategy::PackageComponent,
        TargetStrategy::Other,
    ];
}

pub(crate) struct InstallCandidate
{
    pub(crate) source_root: String,
    /// Human-readable placement label for reports; never branch on it.
    pub(crate) target_strategy: String,
    /// Typed placement strategy execution branches on.
    pub(crate) target: TargetStrategy,
    /// The package-defined component id that matched this candidate, when
    /// `target` is `PackageComponent`; its destination may be keyed by this id
    /// in the package's placement map.
    pub(crate) package_component: Option<ComponentId>,
    pub(crate) file_count: usize,
    pub(crate) total_bytes: u64,
    pub(crate) component_paths: BTreeSet<Component>,
    pub(crate) notes: BTreeSet<String>,
    /// Files that produced this candidate. A single folder can contain files
    /// with different destinations (CLEO scripts beside CLEO text, plugins
    /// beside configs); when two candidates share a source root the planner
    /// installs their files individually instead of copying the whole folder
    /// to both targets.
    pub(crate) file_paths: Vec<String>,
}
