//! Loading adapter packages from the installed and bundled roots: manifest
//! parsing, contract checks (MM-D20), typed lookup and content identity.

use crate::prelude::*;

mod adopt;
mod archive_formats;
mod bootstrap;
mod capability_files;
mod category_rules;
mod claims;
mod codecs;
mod compatibility;
mod compatibility_rules;
mod components;
mod conflicts;
mod content_categories;
mod content_identity;
mod content_viewers;
mod context_rules;
mod contract;
mod dependencies;
mod dependency_resolution;
mod deployment;
mod diagnostics;
mod discovery;
mod game_metadata;
mod graphics_overlays;
mod hazards;
mod host_values;
mod infrastructure;
mod known_names;
mod launch;
mod load_order;
mod manifest;
mod module_check;
mod package_check;
mod package_set;
mod placement;
mod plugin_scope;
mod plugins;
mod provider_files;
mod readme;
mod roots;
mod runtime_generations;
mod runtime_identity;
mod runtime_settings;
mod saves;
mod shapes;
mod snapshot;
mod special_k;
mod strategies;
mod strategy_owners;
mod toml_fields;
mod tool_package;
mod variants;

pub use self::adopt::AdoptSpec;
use self::adopt::{merge_adopt_dependencies, parse_adopt_spec};
pub use self::bootstrap::{BootstrapCheckSpec, BootstrapLaaSpec, BootstrapSpec};
use self::bootstrap::{
    CHECK_FIELDS, merge_bootstrap_dependencies, parse_bootstrap_spec, parse_checks_table,
};
use self::category_rules::{ContentCategoriesSpec, parse_content_categories_spec};
pub(crate) use self::codecs::CodecSpec;
#[cfg(test)]
pub(crate) use self::codecs::CodecIds;
use self::codecs::{CodecsSpec, is_webassembly_binary, merge_codecs_dependencies, parse_codecs_spec};
pub use self::compatibility::{AddonPacksSpec, CompatibilitySpec};
pub use self::compatibility::RiskRuleSpec;
pub use self::compatibility::ManualPayloadRuleSpec;
use self::compatibility::{optional_extension_vocabulary, parse_compatibility_spec};
pub use self::compatibility_rules::{CompatRuleSpec, RuntimeStepSpec};
use self::compatibility_rules::parse_compatibility_rules_file;
pub use self::components::PackageComponentRule;
use self::components::{
    ComponentsSpec, component_rule_patterns, merge_components_dependencies, parse_components_spec,
};
use self::conflicts::{ConflictsSpec, parse_conflicts_spec};
use self::content_identity::package_content_identity;
use self::context_rules::{ContextRulesSpec, merge_context_rules_dependencies, parse_context_rules_spec};
use self::contract::{
    ContractCheckFailure, PackageVersion, check_contract, dependency_ids,
    is_later_contract, parse_dependency,
};
pub use self::dependencies::DependencySpec;
use self::dependencies::{DependenciesSpec, merge_dependencies_dependencies, parse_dependencies_spec};
use self::dependency_resolution::{
    merge_scalar_policy_dependencies, reject_unmet_dependencies, resolve_dependencies,
    resolve_strategy_declarations,
};
use self::deployment::{DeploymentSpec, parse_deployment_spec};
pub use self::diagnostics::{DiagnosticsSpec, ExpectedLogLineSpec, RuntimeLogSpec};
use self::diagnostics::{merge_diagnostics_dependencies, parse_diagnostics_spec};
use self::discovery::{DiscoverySpec, merge_discovery_dependencies, parse_discovery_spec};
pub use self::game_metadata::GameMetadataSpec;
use self::game_metadata::{merge_metadata_dependencies, parse_game_metadata_spec};
pub use self::hazards::{HazardRuleSpec, HazardsSpec};
use self::hazards::parse_hazards_spec;
pub use self::infrastructure::{InfrastructureRuntimeSpec, InfrastructureSpec};
use self::infrastructure::{merge_infrastructure_dependencies, parse_infrastructure_spec};
use self::known_names::{KnownFields, nearest_name, parse_known_fields};
pub use self::known_names::misspelled_name;
pub use self::launch::LaunchSpec;
pub use self::special_k::SpecialKSpec;
use self::special_k::{merge_special_k_dependencies, parse_special_k_spec};
use self::graphics_overlays::parse_graphics_overlays;
pub use self::graphics_overlays::{GraphicsOverlay, ShaderFolder};
pub use self::tool_package::{ToolPackageSpec, tool_package_specs};
use self::tool_package::{merge_tool_package_dependencies, parse_tool_package_fields, parse_tool_package_spec};
use self::launch::parse_launch_spec;
pub use self::load_order::LoadOrderSpec;
use self::load_order::parse_load_order_spec;
use self::manifest::{
    KNOWN_ENVELOPE_KEYS, PackageLocation, load_package_record, load_root,
    parse_manifest,
};
#[cfg(test)]
use self::manifest::PACKAGE_MANIFEST_NAME;
pub use self::package_set::{PackageSet, load_packages};
use self::package_set::{judge_together, read_package_records};
pub use self::placement::PlacementSpec;
use self::placement::parse_placement_spec;
pub use self::plugins::{ExternalPluginSpec, PluginsSpec};
use self::plugins::{
    may_several_plugins_declare, merge_plugins_dependencies, parse_plugins_spec, same_plugin,
};
pub use self::readme::{LayoutRuleSpec, ReadmeSpec, SourceHintSpec};
use self::readme::{merge_readme_dependencies, parse_readme_spec};
pub use self::runtime_generations::RuntimeGenerationSpec;
pub(crate) use self::runtime_generations::RuntimeDestinations;
pub use self::runtime_settings::{LEAST_PRIORITY_LIMIT, RuntimePriorityScale, RuntimeProfilesSpec};
use self::saves::parse_saves_spec;
use self::shapes::{
    ShapesSpec, merge_shapes_dependencies, parse_shapes_spec, shape_rule_patterns,
};
use self::strategies::{
    ExternalStrategySpec, StrategiesSpec, merge_strategies_dependencies, missing_custom_strategy,
    parse_extensible_strategy, parse_strategies_spec, required_extensible_strategy,
};
pub use self::toml_fields::{validate_folder_name, validate_relative_destination};
use self::toml_fields::{
    optional_bool_flag, optional_string_list, optional_text, parse_folder_list, parse_folder_segments,
    parse_relative_folders, parse_string_pairs, parse_toml_table, required_text, string_list,
    validate_discovery_name,
};
use self::variants::{VariantsSpec, merge_variants_dependencies, parse_variants_spec};
pub use sa_mod_manager_plugin_contract::{MODULE_CONTRACT, PACKAGE_CONTRACT};
pub(crate) use self::archive_formats::ArchiveFormatSpec;
pub use self::archive_formats::archive_extensions;
pub use self::module_check::ModuleCheck;
pub use self::package_check::{
    LostPackage, PackageCheck, PackagePlace, check_package, lost_packages, package_folder_identity,
    packages_without,
};
pub use self::roots::{
    environment_package_roots, platform_package_roots, use_configured_package_roots,
};
use self::roots::{PackageRootsSignature, package_roots_signature};
pub use self::snapshot::{HeldPackages, platform_packages};
pub use self::plugin_scope::{
    PluginScope, require_operation_plugin, resolve_operation_plugin, resolve_tool_plugin,
    operation_plugins,
};
use self::roots::list_package_directories;

/// Which root a package was loaded from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageSourceKind
{
    Configured,
    Installed,
    Bundled,
}

/// A lower-precedence package with the same id that a record shadows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackageShadow
{
    pub source: PackageSourceKind,
    pub source_root: PathBuf,
}

/// Package roots in precedence order: configured folders, then installed,
/// then bundled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageRoots
{
    pub configured: Vec<PathBuf>,
    pub installed: PathBuf,
    pub bundled: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedPackage
{
    pub version: String,
    pub contract: String,
    /// The open game identity the package declares.
    pub game: GameId,
    pub capabilities: Vec<CapabilityId>,
    /// Package-defined capability files the host validates but leaves opaque
    /// for plugins and tools: capability id -> file name in the package folder.
    pub(crate) extension_capabilities: BTreeMap<CapabilityId, String>,
    pub metadata: Option<GameMetadataSpec>,
    pub readme: Option<ReadmeSpec>,
    pub compatibility: Option<CompatibilitySpec>,
    pub hazards: Option<HazardsSpec>,
    pub deployment: Option<DeploymentSpec>,
    pub conflicts: Option<ConflictsSpec>,
    pub discovery: Option<DiscoverySpec>,
    pub placement: Option<PlacementSpec>,
    pub saves: Option<SaveSpec>,
    pub components: Option<ComponentsSpec>,
    pub context_rules: Option<ContextRulesSpec>,
    pub dependencies: Option<DependenciesSpec>,
    pub infrastructure: Option<InfrastructureSpec>,
    pub variants: Option<VariantsSpec>,
    pub bootstrap: Option<BootstrapSpec>,
    pub diagnostics: Option<DiagnosticsSpec>,
    pub codecs: Option<CodecsSpec>,
    pub plugins: Option<PluginsSpec>,
    pub strategies: Option<StrategiesSpec>,
    pub shapes: Option<ShapesSpec>,
    pub content_categories: Option<ContentCategoriesSpec>,
    pub load_order: Option<LoadOrderSpec>,
    pub adopt: Option<AdoptSpec>,
    pub launch: Option<LaunchSpec>,
    pub special_k: Option<SpecialKSpec>,
    pub tool_package: Option<ToolPackageSpec>,
    pub graphics_overlays: Vec<GraphicsOverlay>,
    pub depends: Vec<String>,
    pub content_identity: String,
}

impl LoadedPackage
{
    /// Whether the package is made for a later manager: it works here, without what that one added.
    pub fn is_for_later_manager(&self) -> bool
    {
        return is_later_contract(&self.contract);
    }

    /// Whether this package describes a game of its own, rather than data other
    /// packages build on.
    pub fn is_game_package(&self) -> bool
    {
        return self::plugin_scope::belongs_to_a_game(self);
    }
}

/// How a package candidate loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageOutcome
{
    Loaded(LoadedPackage),
    Rejected { reason: String },
    /// Made for a contract this manager cannot read: another major version, or a later one of
    /// which `reason` says what could not be read.
    Skew { package_contract: String, host_contract: String, reason: Option<String> },
}

/// One package candidate discovered under a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageRecord
{
    pub id: String,
    pub source: PackageSourceKind,
    pub source_root: PathBuf,
    pub directory: PathBuf,
    pub outcome: PackageOutcome,
    pub shadows: Vec<PackageShadow>,
}

impl PackageRecord
{
    /// The packages it depends on, in the order in which it names them.
    pub(crate) fn dependency_ids(&self) -> Vec<String>
    {
        return match &self.outcome
        {
            PackageOutcome::Loaded(package) => dependency_ids(&package.depends),
            PackageOutcome::Rejected { .. } | PackageOutcome::Skew { .. } => Vec::new(),
        };
    }

    /// What is wrong with a file of the package that is read after it is loaded. Such a file is
    /// read whole or not at all: leaving out a condition of a checklist or of an edit would make
    /// it say something else.
    pub(crate) fn file_problem(&self, problem: &AppError) -> AppError
    {
        let is_for_later = matches!(&self.outcome, PackageOutcome::Loaded(package) if package.is_for_later_manager());
        let advice = if is_for_later { "; the package is made for a later manager, so update the manager" } else { "" };
        return AppError::Usage(format!("package `{}`: {problem}{advice}", self.id));
    }
}

#[cfg(test)]
mod tests;
