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
mod variants;

pub(crate) use self::adopt::AdoptSpec;
use self::adopt::{merge_adopt_dependencies, parse_adopt_spec};
pub(crate) use self::bootstrap::{BootstrapCheckSpec, BootstrapLaaSpec, BootstrapSpec};
use self::bootstrap::{
    CHECK_FIELDS, merge_bootstrap_dependencies, parse_bootstrap_spec, parse_checks_table,
};
use self::category_rules::{ContentCategoriesSpec, parse_content_categories_spec};
pub(crate) use self::codecs::{CodecIds, CodecSpec};
use self::codecs::{CodecsSpec, is_webassembly_binary, merge_codecs_dependencies, parse_codecs_spec};
pub(crate) use self::compatibility::{AddonPacksSpec, CompatibilitySpec, RiskRuleSpec};
use self::compatibility::{ManualPayloadRuleSpec, optional_extension_vocabulary, parse_compatibility_spec};
pub(crate) use self::compatibility_rules::{CompatRuleSpec, RuntimeStepSpec};
use self::compatibility_rules::parse_compatibility_rules_file;
pub(crate) use self::components::PackageComponentRule;
use self::components::{
    ComponentsSpec, component_rule_patterns, merge_components_dependencies, parse_components_spec,
};
use self::conflicts::{ConflictsSpec, parse_conflicts_spec};
use self::content_identity::package_content_identity;
use self::context_rules::{ContextRulesSpec, merge_context_rules_dependencies, parse_context_rules_spec};
use self::contract::{
    ContractCheckFailure, PackageVersion, check_contract, dependency_ids,
    parse_dependency,
};
pub(crate) use self::dependencies::DependencySpec;
use self::dependencies::{DependenciesSpec, merge_dependencies_dependencies, parse_dependencies_spec};
use self::dependency_resolution::{
    merge_scalar_policy_dependencies, reject_unmet_dependencies, resolve_dependencies,
    resolve_strategy_declarations,
};
use self::deployment::{DeploymentSpec, parse_deployment_spec};
pub(crate) use self::diagnostics::{DiagnosticsSpec, RuntimeLogSpec};
use self::diagnostics::{merge_diagnostics_dependencies, parse_diagnostics_spec};
use self::discovery::{DiscoverySpec, merge_discovery_dependencies, parse_discovery_spec};
pub(crate) use self::game_metadata::GameMetadataSpec;
use self::game_metadata::{merge_metadata_dependencies, parse_game_metadata_spec};
pub(crate) use self::hazards::{HazardRuleSpec, HazardsSpec};
use self::hazards::parse_hazards_spec;
pub(crate) use self::infrastructure::{InfrastructureRuntimeSpec, InfrastructureSpec};
use self::infrastructure::{merge_infrastructure_dependencies, parse_infrastructure_spec};
use self::known_names::{KnownFields, nearest_name, parse_known_fields, refuse_unknown_fields};
pub(crate) use self::launch::LaunchSpec;
pub(crate) use self::special_k::SpecialKSpec;
use self::special_k::{merge_special_k_dependencies, parse_special_k_spec};
use self::launch::parse_launch_spec;
pub(crate) use self::load_order::LoadOrderSpec;
use self::load_order::parse_load_order_spec;
use self::manifest::{
    KNOWN_ENVELOPE_KEYS, PackageLocation, load_package_record, load_root,
    parse_manifest,
};
#[cfg(test)]
use self::manifest::PACKAGE_MANIFEST_NAME;
pub(crate) use self::package_set::{PackageSet, load_packages};
use self::package_set::{judge_together, read_package_records};
pub(crate) use self::placement::PlacementSpec;
use self::placement::parse_placement_spec;
pub(crate) use self::plugins::{ExternalPluginSpec, PluginsSpec};
use self::plugins::{
    may_several_plugins_declare, merge_plugins_dependencies, parse_plugins_spec, same_plugin,
};
pub(crate) use self::readme::{LayoutRuleSpec, ReadmeSpec, SourceHintSpec};
use self::readme::{merge_readme_dependencies, parse_readme_spec};
pub(crate) use self::runtime_generations::{RuntimeDestinations, RuntimeGenerationSpec};
pub(crate) use self::runtime_settings::{LEAST_PRIORITY_LIMIT, RuntimePriorityScale, RuntimeProfilesSpec};
use self::saves::parse_saves_spec;
use self::shapes::{
    ShapesSpec, merge_shapes_dependencies, parse_shapes_spec, shape_rule_patterns,
};
use self::strategies::{
    ExternalStrategySpec, StrategiesSpec, merge_strategies_dependencies, missing_custom_strategy,
    parse_extensible_strategy, parse_strategies_spec, required_extensible_strategy,
};
pub(crate) use self::toml_fields::{validate_folder_name, validate_relative_destination};
use self::toml_fields::{
    optional_bool_flag, optional_string_list, optional_text, parse_folder_list, parse_folder_segments,
    parse_relative_folders, parse_string_pairs, parse_toml_table, required_text, string_list,
    validate_discovery_name,
};
use self::variants::{VariantsSpec, merge_variants_dependencies, parse_variants_spec};
pub(crate) use sa_mod_manager_plugin_contract::{MODULE_CONTRACT, PACKAGE_CONTRACT};
pub(crate) use self::archive_formats::ArchiveFormatSpec;
pub(crate) use self::module_check::ModuleCheck;
pub(crate) use self::package_check::{
    LostPackage, PackageCheck, PackagePlace, check_package, lost_packages, package_folder_identity,
    packages_without,
};
pub(crate) use self::roots::{
    environment_package_roots, platform_package_roots, use_configured_package_roots,
};
use self::roots::{PackageRootsSignature, package_roots_signature};
pub(crate) use self::snapshot::{HeldPackages, platform_packages};
pub(crate) use self::plugin_scope::{
    PluginScope, require_operation_plugin, resolve_operation_plugin, resolve_tool_plugin,
    sole_operation_plugin,
};
use self::roots::list_package_directories;

/// Which root a package was loaded from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PackageSourceKind
{
    Configured,
    Installed,
    Bundled,
}

/// A lower-precedence package with the same id that a record shadows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PackageShadow
{
    pub(crate) source: PackageSourceKind,
    pub(crate) source_root: PathBuf,
}

/// Package roots in precedence order: configured folders, then installed,
/// then bundled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageRoots
{
    pub(crate) configured: Vec<PathBuf>,
    pub(crate) installed: PathBuf,
    pub(crate) bundled: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadedPackage
{
    pub(crate) version: String,
    pub(crate) contract: String,
    /// The open game identity the package declares.
    pub(crate) game: GameId,
    pub(crate) capabilities: Vec<CapabilityId>,
    /// Package-defined capability files the host validates but leaves opaque
    /// for plugins and tools: capability id -> file name in the package folder.
    pub(crate) extension_capabilities: BTreeMap<CapabilityId, String>,
    pub(crate) metadata: Option<GameMetadataSpec>,
    pub(crate) readme: Option<ReadmeSpec>,
    pub(crate) compatibility: Option<CompatibilitySpec>,
    pub(crate) hazards: Option<HazardsSpec>,
    pub(crate) deployment: Option<DeploymentSpec>,
    pub(crate) conflicts: Option<ConflictsSpec>,
    pub(crate) discovery: Option<DiscoverySpec>,
    pub(crate) placement: Option<PlacementSpec>,
    pub(crate) saves: Option<SaveSpec>,
    pub(crate) components: Option<ComponentsSpec>,
    pub(crate) context_rules: Option<ContextRulesSpec>,
    pub(crate) dependencies: Option<DependenciesSpec>,
    pub(crate) infrastructure: Option<InfrastructureSpec>,
    pub(crate) variants: Option<VariantsSpec>,
    pub(crate) bootstrap: Option<BootstrapSpec>,
    pub(crate) diagnostics: Option<DiagnosticsSpec>,
    pub(crate) codecs: Option<CodecsSpec>,
    pub(crate) plugins: Option<PluginsSpec>,
    pub(crate) strategies: Option<StrategiesSpec>,
    pub(crate) shapes: Option<ShapesSpec>,
    pub(crate) content_categories: Option<ContentCategoriesSpec>,
    pub(crate) load_order: Option<LoadOrderSpec>,
    pub(crate) adopt: Option<AdoptSpec>,
    pub(crate) launch: Option<LaunchSpec>,
    pub(crate) special_k: Option<SpecialKSpec>,
    pub(crate) depends: Vec<String>,
    pub(crate) content_identity: String,
}

impl LoadedPackage
{
    /// Whether this package describes a game of its own, rather than data other
    /// packages build on.
    pub(crate) fn is_game_package(&self) -> bool
    {
        return self::plugin_scope::belongs_to_a_game(self);
    }
}

/// How a package candidate loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PackageOutcome
{
    Loaded(LoadedPackage),
    Rejected { reason: String },
    Skew { package_contract: String, host_contract: String },
}

/// One package candidate discovered under a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageRecord
{
    pub(crate) id: String,
    pub(crate) source: PackageSourceKind,
    pub(crate) source_root: PathBuf,
    pub(crate) directory: PathBuf,
    pub(crate) outcome: PackageOutcome,
    pub(crate) shadows: Vec<PackageShadow>,
}

#[cfg(test)]
mod tests;
