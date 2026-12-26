//! Host operation names an executable package plugin can declare and the host invokes.
//! One typed vocabulary keeps package validation and host dispatch from drifting.

use crate::prelude::*;
use std::fmt;

/// Whose plugin may answer an operation when packages for several games are
/// loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OperationOwner
{
    /// One game's rules or file formats: another game's plugin gives a wrong
    /// answer, so the host resolves it for a game folder or for a file.
    Game,
    /// A tool or script runtime several games use. Its requests carry
    /// everything the plugin needs, so any loaded package may ship it.
    Tool,
}

/// Invoke an operation no game owns (`OperationOwner::Tool`). When several
/// packages ship it, the game `install_root` lies in answers with its own.
pub(crate) fn invoke_package_plugin(
    operation: PluginOperation,
    payload: &serde_json::Value,
    install_root: &std::path::Path,
) -> Result<serde_json::Value, AppError>
{
    let Some(plugin) =
        crate::capabilities::resolve_tool_plugin(Some(install_root), operation)?
    else
    {
        return Err(AppError::Usage(format!(
            "no loaded package enables the `{}` plugin",
            operation.id()
        )));
    };
    return crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        install_root,
        operation.id(),
        payload,
    );
}

/// A host operation a package plugin module can declare and execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// plugin-contract: PluginOperation
// plugin-operation-vocabulary: PluginOperation
pub(crate) enum PluginOperation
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
    ImgArchive,
    ArchiveFormat,
    SpecialK,
    ModloaderIni,
    CleoRuntime,
    GameDoctors,
    Diagnose,
}

impl PluginOperation
{
    pub(crate) const ALL: [PluginOperation; 42] = [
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
        PluginOperation::ImgArchive,
        PluginOperation::ArchiveFormat,
        PluginOperation::SpecialK,
        PluginOperation::ModloaderIni,
        PluginOperation::CleoRuntime,
        PluginOperation::GameDoctors,
        PluginOperation::Diagnose,
    ];

    pub(crate) fn id(&self) -> &'static str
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
            PluginOperation::ImgArchive => "img_archive",
            PluginOperation::ArchiveFormat => "archive_format",
            PluginOperation::SpecialK => "special_k",
            PluginOperation::ModloaderIni => "modloader_ini", // domain-vocabulary: allow: stable plugin operation id
            PluginOperation::CleoRuntime => "cleo_runtime", // domain-vocabulary: allow: stable plugin operation id
            PluginOperation::GameDoctors => "game_doctors",
            PluginOperation::Diagnose => "diagnose",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|operation| operation.id() == id);
    }

    /// Whether one package may hold several plugins for this operation, because
    /// something other than the operation says whose answer counts. An archive
    /// format is claimed by extension, the merges of one target must agree, and
    /// a strategy is run by the plugin its declaration names.
    pub(crate) fn allows_several_plugins(self) -> bool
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
    pub(crate) fn owner(self) -> OperationOwner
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
            | PluginOperation::ImgArchive
            | PluginOperation::ArchiveFormat => OperationOwner::Game,
            // A graphics tool, two script runtimes that several games use, and
            // findings about the tools around any game.
            PluginOperation::SpecialK
            | PluginOperation::ModloaderIni
            | PluginOperation::CleoRuntime
            | PluginOperation::GameDoctors => OperationOwner::Tool,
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

#[cfg(test)]
mod tests;
