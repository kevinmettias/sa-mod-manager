//! The operations a package's module can answer.

use std::fmt;

/// What the host asks a package's codec about the game's own files, declared in
/// `codecs.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CodecOperation
{
    /// `file`, `prefix` -> `{"items": [[key, name], ...] | null}`: the names a
    /// text or table file of the game gives its items.
    ItemNames,
    /// `grid?`, `name?` -> `{"identity": string | null}`: a value that changes
    /// when the files the codec reads change, for a cache.
    SourceIdentity,
    /// `grid?`, `name?` -> `{"image": {"width", "height", "rgba_ptr",
    /// "rgba_len"} | null}`: the game's map, as `width * height * 4` bytes at
    /// `rgba_ptr` in the module's memory. `rgba_hex` in place of the two is
    /// accepted, and suits small images only.
    MapImage,
    /// `part?` -> `{"drawing": {"ptr", "len"} | null, "parts": number?, "finest":
    /// number?}`: the game's map as coloured triangles in the coordinates of the
    /// positions, for a game that draws it from shapes or whose world can be drawn.
    /// They are `len` bytes at `ptr` in the module's memory, as
    /// `MapDrawing::to_bytes` writes them: the number of corners, then each corner's x
    /// and y and its red, green and blue with one byte to fill up, then three corner
    /// numbers for each triangle, all of four bytes with the lowest first. A later
    /// triangle lies over an earlier one. With the highest bit of the first number set,
    /// a height for each corner follows the corners, and the higher triangle lies over
    /// the lower one.
    ///
    /// A map that is too large for one answer comes in `parts`: the host asks without
    /// a `part` for the first, and then for each other one by its number from 1, in any
    /// order and several at once. A part with nothing in it is null. `finest` is how
    /// small a thing is still made out, in the same coordinates: the host then leaves
    /// out the triangles that others cover.
    MapDrawing,
    /// `{"world": {"ptr", "len"} | null}`: what stands where in the game's world, as
    /// `World::to_bytes` of `sa-mod-manager-world-scene` writes it: the models, each with
    /// two texts of the module's own that say where its shape and its textures are, the
    /// things with the number of their model, their place and their turn, and the water.
    /// The program paints the world from above with it.
    World,
    /// `names` -> `{"shapes": {"ptr", "len"} | null}`: the shapes that these texts of the
    /// world name, in their order, as `Shape::all_to_bytes` writes them.
    WorldShapes,
    /// `names` -> `{"textures": {"ptr", "len"} | null}`: the textures that these texts of
    /// the world name, in their order, as `PackedTexture::all_to_bytes` writes them.
    WorldTextures,
    /// `names?` -> `{"icons": [{"name", "width", "height", "rgba_ptr",
    /// "rgba_len"}, ...] | null}`: the marks the game puts on its own map, by
    /// the names it gives their textures, in lower case. The pixels are as
    /// those of a map, with straight alpha. `names` are the ones the package
    /// uses: a codec can leave the others out, and leaves out what the game
    /// does not have. An empty list is refused unless `names` is there.
    MapIcons,
    /// `bytes_hex` -> `{"bytes_hex": string | null}`: the plain bytes of a save
    /// the game encrypts or packs.
    DecryptSave,
    /// `bytes_hex` -> `{"bytes_hex": string | null}`: what `decrypt_save`
    /// returned, with values changed in place, as a save file again.
    EncryptSave,
    /// `{"positions": [[x, y], ...] | null, "ids": [item id, ...]?}`: where the
    /// items of a checklist are, with one id for each position. Without `ids`
    /// the positions are in checklist order. `heights`, one number or null for
    /// each position, says how high each of them lies. An empty list is refused:
    /// a codec that finds nothing fails and says why.
    MarkerPositions,
    /// `{"areas": [{"name": string, "outline": [[x, y], ...]}, ...] | null}`:
    /// the districts of the game's world as polygons of three corners or more,
    /// in the coordinates of the positions. An empty list is refused here too.
    Areas,
    /// `{"roads": [{"ends": [number, number], "kind": "highway" | "street" |
    /// "lane", "one_way": bool?, "line": [[x, y], ...]}, ...] | null}`: the
    /// roads of the game's world, each from one crossing to the next. Roads
    /// that meet have the crossing's number in common. A road that is one way
    /// leads from its first end to its second. An empty list is refused.
    Roads,
}

impl CodecOperation
{
    /// Every operation.
    pub const ALL: [CodecOperation; 13] = [
        CodecOperation::ItemNames,
        CodecOperation::SourceIdentity,
        CodecOperation::MapImage,
        CodecOperation::MapDrawing,
        CodecOperation::World,
        CodecOperation::WorldShapes,
        CodecOperation::WorldTextures,
        CodecOperation::MapIcons,
        CodecOperation::DecryptSave,
        CodecOperation::EncryptSave,
        CodecOperation::MarkerPositions,
        CodecOperation::Areas,
        CodecOperation::Roads,
    ];

    /// The name in a package's `operations` and in a request.
    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            CodecOperation::ItemNames => "item_names",
            CodecOperation::SourceIdentity => "source_identity",
            CodecOperation::MapImage => "map_image",
            CodecOperation::MapDrawing => "map_drawing",
            CodecOperation::World => "world",
            CodecOperation::WorldShapes => "world_shapes",
            CodecOperation::WorldTextures => "world_textures",
            CodecOperation::MapIcons => "map_icons",
            CodecOperation::DecryptSave => "decrypt_save",
            CodecOperation::EncryptSave => "encrypt_save",
            CodecOperation::MarkerPositions => "marker_positions",
            CodecOperation::Areas => "areas",
            CodecOperation::Roads => "roads",
        };
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|operation| return operation.id() == id);
    }
}

impl fmt::Display for CodecOperation
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Whose plugin may answer an operation when packages for several games are
/// loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationOwner
{
    /// One game's rules or file formats: another game's plugin gives a wrong
    /// answer, so the host resolves it for a game folder or for a file.
    Game,
    /// A tool or script runtime several games use. Its requests carry
    /// everything the plugin needs, so any loaded package may ship it.
    Tool,
}

/// What the host asks a package's plugin, declared in `plugins.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// plugin-contract: PluginOperation
// plugin-operation-vocabulary: PluginOperation
pub enum PluginOperation
{
    ValidateProposal,
    ValidateLaunch,
    ClassifyEntry,
    ValidateRollback,
    ValidateDeploymentPlan,
    ValidateAdopt,
    ValidateBootstrapInstall,
    ValidateBootstrapUninstall,
    AnalyzeConflict,
    ValidateEnvironmentDelete,
    ValidateImport,
    // plugin-operation-class: merge
    TransformArchiveEntry,
    ValidateModRemoval,
    ValidateSaveRestore,
    ValidateStateRestore,
    ValidateTrashRestore,
    ValidateTrashDelete,
    ValidateUpdateApply,
    ValidateUpdateRollback,
    // plugin-operation-class: decision
    ResolveDeployment,
    // plugin-operation-class: decision
    ResolveLaunch,
    // plugin-operation-class: decision
    ResolveConflicts,
    // plugin-operation-class: decision
    ResolveLoadOrder,
    // plugin-operation-class: decision
    ResolvePlacement,
    // plugin-operation-class: decision
    ResolveSaves,
    // plugin-operation-class: decision
    ResolveBootstrap,
    // plugin-operation-class: decision
    DiscoverInstall,
    // plugin-operation-class: proposal
    ProposeOperations,
    // plugin-operation-class: merge
    SemanticMerge,
    DetectInstallCandidate,
    ReadmeCompatibility,
    DetectGameVersion,
    SaveRecency,
    SaveMetadata,
    SaveCodec,
    ArchiveFormat,
    SpecialK,
    LoaderConfig,
    ScriptRuntime,
    GameDoctors,
    Diagnose,
    /// `action = "read"` with the `manifest` text of a tool's package -> what it
    /// writes; `action = "write"` with the files to add -> the texts of a new one.
    ToolPackage,
}

impl PluginOperation
{
    /// Every operation.
    pub const ALL: [PluginOperation; 42] = [
        PluginOperation::ValidateProposal,
        PluginOperation::ValidateLaunch,
        PluginOperation::ClassifyEntry,
        PluginOperation::ValidateRollback,
        PluginOperation::ValidateDeploymentPlan,
        PluginOperation::ValidateAdopt,
        PluginOperation::ValidateBootstrapInstall,
        PluginOperation::ValidateBootstrapUninstall,
        PluginOperation::AnalyzeConflict,
        PluginOperation::ValidateEnvironmentDelete,
        PluginOperation::ValidateImport,
        PluginOperation::TransformArchiveEntry,
        PluginOperation::ValidateModRemoval,
        PluginOperation::ValidateSaveRestore,
        PluginOperation::ValidateStateRestore,
        PluginOperation::ValidateTrashRestore,
        PluginOperation::ValidateTrashDelete,
        PluginOperation::ValidateUpdateApply,
        PluginOperation::ValidateUpdateRollback,
        PluginOperation::ResolveDeployment,
        PluginOperation::ResolveLaunch,
        PluginOperation::ResolveConflicts,
        PluginOperation::ResolveLoadOrder,
        PluginOperation::ResolvePlacement,
        PluginOperation::ResolveSaves,
        PluginOperation::ResolveBootstrap,
        PluginOperation::DiscoverInstall,
        PluginOperation::ProposeOperations,
        PluginOperation::SemanticMerge,
        PluginOperation::DetectInstallCandidate,
        PluginOperation::ReadmeCompatibility,
        PluginOperation::DetectGameVersion,
        PluginOperation::SaveRecency,
        PluginOperation::SaveMetadata,
        PluginOperation::SaveCodec,
        PluginOperation::ArchiveFormat,
        PluginOperation::SpecialK,
        PluginOperation::LoaderConfig,
        PluginOperation::ScriptRuntime,
        PluginOperation::GameDoctors,
        PluginOperation::Diagnose,
        PluginOperation::ToolPackage,
    ];

    /// The name in a package's `operations` and in a request.
    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            PluginOperation::ValidateProposal => "validate_proposal",
            PluginOperation::ValidateLaunch => "validate_launch",
            PluginOperation::ClassifyEntry => "classify_entry",
            PluginOperation::ValidateRollback => "validate_rollback",
            PluginOperation::ValidateDeploymentPlan => "validate_deployment_plan",
            PluginOperation::ValidateAdopt => "validate_adopt",
            PluginOperation::ValidateBootstrapInstall => "validate_bootstrap_install",
            PluginOperation::ValidateBootstrapUninstall => "validate_bootstrap_uninstall",
            PluginOperation::AnalyzeConflict => "analyze_conflict",
            PluginOperation::ValidateEnvironmentDelete => "validate_environment_delete",
            PluginOperation::ValidateImport => "validate_import",
            PluginOperation::TransformArchiveEntry => "transform_archive_entry",
            PluginOperation::ValidateModRemoval => "validate_mod_removal",
            PluginOperation::ValidateSaveRestore => "validate_save_restore",
            PluginOperation::ValidateStateRestore => "validate_state_restore",
            PluginOperation::ValidateTrashRestore => "validate_trash_restore",
            PluginOperation::ValidateTrashDelete => "validate_trash_delete",
            PluginOperation::ValidateUpdateApply => "validate_update_apply",
            PluginOperation::ValidateUpdateRollback => "validate_update_rollback",
            PluginOperation::ResolveDeployment => "resolve_deployment",
            PluginOperation::ResolveLaunch => "resolve_launch",
            PluginOperation::ResolveConflicts => "resolve_conflicts",
            PluginOperation::ResolveLoadOrder => "resolve_load_order",
            PluginOperation::ResolvePlacement => "resolve_placement",
            PluginOperation::ResolveSaves => "resolve_saves",
            PluginOperation::ResolveBootstrap => "resolve_bootstrap",
            PluginOperation::DiscoverInstall => "discover_install",
            PluginOperation::ProposeOperations => "propose_operations",
            PluginOperation::SemanticMerge => "semantic_merge",
            PluginOperation::DetectInstallCandidate => "detect_install_candidate",
            PluginOperation::ReadmeCompatibility => "readme_compatibility",
            PluginOperation::DetectGameVersion => "detect_game_version",
            PluginOperation::SaveRecency => "save_recency",
            PluginOperation::SaveMetadata => "save_metadata",
            PluginOperation::SaveCodec => "save_codec",
            PluginOperation::ArchiveFormat => "archive_format",
            PluginOperation::SpecialK => "special_k",
            PluginOperation::LoaderConfig => "loader_config",
            PluginOperation::ScriptRuntime => "script_runtime",
            PluginOperation::GameDoctors => "game_doctors",
            PluginOperation::Diagnose => "diagnose",
            PluginOperation::ToolPackage => "tool_package",
        };
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|operation| return operation.id() == id);
    }

    /// Whether one package may hold several plugins for this operation, because
    /// something other than the operation says whose answer counts. An archive
    /// format is claimed by extension, the merges of one target must agree, and
    /// a strategy is run by the plugin its declaration names.
    #[must_use]
    pub fn allows_several_plugins(self) -> bool
    {
        return matches!(
            self,
            PluginOperation::ArchiveFormat
                | PluginOperation::SemanticMerge
                | PluginOperation::ResolveDeployment
                | PluginOperation::ResolveLaunch
                | PluginOperation::ResolveConflicts
                | PluginOperation::ResolveLoadOrder
                | PluginOperation::ResolvePlacement
                | PluginOperation::ResolveSaves
                | PluginOperation::ResolveBootstrap
        );
    }

    /// Whose plugin may answer this operation. The match names every
    /// operation, so a new one is classified before it can be resolved.
    #[must_use]
    pub fn owner(self) -> OperationOwner
    {
        return match self
        {
            // Decisions about one game's folder, profile, archives or history.
            PluginOperation::ValidateProposal
            | PluginOperation::ValidateLaunch
            | PluginOperation::ClassifyEntry
            | PluginOperation::ValidateRollback
            | PluginOperation::ValidateDeploymentPlan
            | PluginOperation::ValidateAdopt
            | PluginOperation::ValidateBootstrapInstall
            | PluginOperation::ValidateBootstrapUninstall
            | PluginOperation::AnalyzeConflict
            | PluginOperation::ValidateEnvironmentDelete
            | PluginOperation::ValidateImport
            | PluginOperation::TransformArchiveEntry
            | PluginOperation::ValidateModRemoval
            | PluginOperation::ValidateSaveRestore
            | PluginOperation::ValidateStateRestore
            | PluginOperation::ValidateTrashRestore
            | PluginOperation::ValidateTrashDelete
            | PluginOperation::ValidateUpdateApply
            | PluginOperation::ValidateUpdateRollback
            | PluginOperation::ResolveDeployment
            | PluginOperation::ResolveLaunch
            | PluginOperation::ResolveConflicts
            | PluginOperation::ResolveLoadOrder
            | PluginOperation::ResolvePlacement
            | PluginOperation::ResolveSaves
            | PluginOperation::ResolveBootstrap
            | PluginOperation::DiscoverInstall
            | PluginOperation::ProposeOperations
            | PluginOperation::SemanticMerge
            | PluginOperation::DetectInstallCandidate
            | PluginOperation::ReadmeCompatibility
            | PluginOperation::DetectGameVersion
            | PluginOperation::Diagnose => OperationOwner::Game,
            // Readers of one game's save and archive formats.
            PluginOperation::SaveRecency
            | PluginOperation::SaveMetadata
            | PluginOperation::SaveCodec
            | PluginOperation::ArchiveFormat => OperationOwner::Game,
            // A graphics tool, two script runtimes that several games use, findings
            // about the tools around any game, and the packages of a modding tool.
            PluginOperation::SpecialK
            | PluginOperation::LoaderConfig
            | PluginOperation::ScriptRuntime
            | PluginOperation::GameDoctors
            | PluginOperation::ToolPackage => OperationOwner::Tool,
        };
    }
}

impl fmt::Display for PluginOperation
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}
