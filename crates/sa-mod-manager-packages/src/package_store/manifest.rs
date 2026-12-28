//! Reading a package folder: its `package.toml` and every capability file that names.

use super::{
    CompatibilitySpec, ContractCheckFailure, LoadedPackage, PackageOutcome,
    PACKAGE_CONTRACT, PackageRecord, PackageShadow, PackageSourceKind, check_contract, is_later_contract,
    list_package_directories,
    optional_string_list, package_content_identity, parse_adopt_spec, parse_bootstrap_spec,
    parse_codecs_spec, parse_compatibility_rules_file, parse_compatibility_spec, parse_components_spec,
    parse_conflicts_spec, parse_content_categories_spec, parse_context_rules_spec,
    parse_dependencies_spec, parse_deployment_spec, parse_diagnostics_spec, parse_discovery_spec,
    parse_game_metadata_spec, parse_hazards_spec, parse_infrastructure_spec, parse_launch_spec,
    parse_load_order_spec, parse_placement_spec, parse_plugins_spec, parse_readme_spec,
    parse_saves_spec, parse_shapes_spec, parse_special_k_spec, parse_graphics_overlays, parse_tool_package_spec, parse_strategies_spec, parse_variants_spec, required_text,
    string_list, capability_files,
};
use crate::prelude::*;

pub(super) const PACKAGE_MANIFEST_NAME: &str = "package.toml";

pub(super) const KNOWN_ENVELOPE_KEYS: [&str; 6] = [
    "id",
    "version",
    "contract",
    "adapter",
    "capabilities",
    "depends",
];

#[derive(Clone, Debug)]
pub(super) struct PackageLocation
{
    pub(super) id: String,
    pub(super) source: PackageSourceKind,
    pub(super) source_root: PathBuf,
    pub(super) directory: PathBuf,
}

impl PackageLocation
{
    fn record(self, outcome: PackageOutcome) -> PackageRecord
    {
        return PackageRecord {
            id: self.id,
            source: self.source,
            source_root: self.source_root,
            directory: self.directory,
            outcome,
            shadows: Vec::new(),
        };
    }

    fn rejected(self, reason: String) -> PackageRecord
    {
        return self.record(PackageOutcome::Rejected { reason });
    }
}

pub(super) fn load_root(
    source: PackageSourceKind,
    root: &Path,
    records: &mut BTreeMap<String, PackageRecord>,
) -> Result<(), AppError>
{
    for (id, directory) in list_package_directories(root)?
    {
        let location = PackageLocation {
            id: id.clone(),
            source,
            source_root: root.to_path_buf(),
            directory,
        };
        let record = load_package_record(location);
        match records.entry(id)
        {
            std::collections::btree_map::Entry::Vacant(entry) =>
            {
                entry.insert(record);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) =>
            {
                entry.get_mut().shadows.push(PackageShadow {
                    source,
                    source_root: root.to_path_buf(),
                });
            }
        }
    }
    return Ok(());
}

pub(super) fn load_package_record(location: PackageLocation) -> PackageRecord
{
    let table = match parse_manifest(&location)
    {
        Ok(table) => table,
        Err(reason) => return location.rejected(reason),
    };
    match check_contract(&table)
    {
        Ok(()) => {}
        Err(ContractCheckFailure::Rejected { reason }) => return location.rejected(reason),
        Err(ContractCheckFailure::Skew {
            package_contract,
            host_contract,
        }) =>
        {
            return location.record(PackageOutcome::Skew {
                package_contract,
                host_contract,
                reason: None,
            });
        }
    }
    let contract = required_text(&table, "contract").unwrap_or_default();
    return match parse_loaded_package(&location, &table)
    {
        Ok(package) => location.record(PackageOutcome::Loaded(package)),
        Err(reason) if is_later_contract(contract) => location.record(PackageOutcome::Skew {
            package_contract: contract.to_string(),
            host_contract: PACKAGE_CONTRACT.to_string(),
            reason: Some(reason),
        }),
        Err(reason) => location.rejected(reason),
    };
}

pub(super) fn parse_manifest(location: &PackageLocation) -> Result<toml::Table, String>
{
    let manifest_path = location.directory.join(PACKAGE_MANIFEST_NAME);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|err| format!("read {}: {err}", manifest_path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", manifest_path.display()))?;
    let toml::Value::Table(table) = parsed else
    {
        return Err(format!("{} is not a TOML table", manifest_path.display()));
    };
    return Ok(table);
}

fn parse_loaded_package(location: &PackageLocation, table: &toml::Table) -> Result<LoadedPackage, String>
{
    let id = required_text(table, "id")?;
    if id != location.id
    {
        return Err(format!(
            "package id `{id}` does not match its directory `{}`",
            location.id
        ));
    }
    PackageId::parse(id)?;
    let version = required_text(table, "version")?.to_string();
    let contract = required_text(table, "contract")?.to_string();
    let game_text = required_text(table, "adapter")?;
    let game = GameId::parse(game_text)?;
    let capability_texts = string_list(table, "capabilities")?;
    let mut capabilities = Vec::with_capacity(capability_texts.len());
    for capability in &capability_texts
    {
        capabilities.push(CapabilityId::parse(capability)?);
    }
    let extension_capabilities =
        capability_files::validate_capability_files(&location.directory, &capabilities)?;
    let metadata = if capabilities.iter().any(|capability| capability.as_str() == "game")
    {
        Some(parse_game_metadata_spec(&location.directory.join("game.toml"))?)
    }
    else
    {
        None
    };
    let readme = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "readme")
    {
        Some(parse_readme_spec(&location.directory.join("readme.toml"))?)
    }
    else
    {
        None
    };
    let mut compatibility = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "compatibility")
    {
        Some(parse_compatibility_spec(
            &location.directory.join("compatibility.toml"),
        )?)
    }
    else
    {
        None
    };
    if capabilities
        .iter()
        .any(|capability| capability.as_str() == "compatibility-rules")
    {
        let rules = parse_compatibility_rules_file(
            &location.directory.join("compatibility-rules.json"),
        )?;
        compatibility
            .get_or_insert_with(CompatibilitySpec::default)
            .compatibility_rules = rules;
    }
    let hazards = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "hazards")
    {
        Some(parse_hazards_spec(&location.directory.join("hazards.toml"))?)
    }
    else
    {
        None
    };
    let deployment = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "deployment")
    {
        Some(parse_deployment_spec(
            &location.directory.join("deployment.toml"),
        )?)
    }
    else
    {
        None
    };
    let conflicts = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "conflicts")
    {
        Some(parse_conflicts_spec(
            &location.directory.join("conflicts.toml"),
        )?)
    }
    else
    {
        None
    };
    let discovery = if capabilities.iter().any(|capability| capability.as_str() == "discovery")
    {
        Some(parse_discovery_spec(&location.directory.join("discovery.toml"))?)
    }
    else
    {
        None
    };
    let placement = if capabilities.iter().any(|capability| capability.as_str() == "placement")
    {
        Some(parse_placement_spec(&location.directory.join("placement.toml"))?)
    }
    else
    {
        None
    };
    let saves = if capabilities.iter().any(|capability| capability.as_str() == "saves")
    {
        Some(parse_saves_spec(&location.directory.join("saves.toml"))?)
    }
    else
    {
        None
    };
    let components = if capabilities.iter().any(|capability| capability.as_str() == "components")
    {
        Some(parse_components_spec(&location.directory.join("components.toml"))?)
    }
    else
    {
        None
    };
    let context_rules = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "context-rules")
    {
        Some(parse_context_rules_spec(
            &location.directory.join("context-rules.toml"),
        )?)
    }
    else
    {
        None
    };
    let dependencies = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "dependencies")
    {
        Some(parse_dependencies_spec(
            &location.directory.join("dependencies.toml"),
        )?)
    }
    else
    {
        None
    };
    let infrastructure = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "infrastructure")
    {
        Some(parse_infrastructure_spec(
            &location.directory.join("infrastructure.toml"),
        )?)
    }
    else
    {
        None
    };
    let variants = if capabilities.iter().any(|capability| capability.as_str() == "variants")
    {
        Some(parse_variants_spec(&location.directory.join("variants.toml"))?)
    }
    else
    {
        None
    };
    let bootstrap = if capabilities.iter().any(|capability| capability.as_str() == "bootstrap")
    {
        Some(parse_bootstrap_spec(&location.directory.join("bootstrap.toml"))?)
    }
    else
    {
        None
    };
    let diagnostics = if capabilities.iter().any(|capability| capability.as_str() == "diagnostics")
    {
        Some(parse_diagnostics_spec(&location.directory.join("diagnostics.toml"))?)
    }
    else
    {
        None
    };
    let codecs = if capabilities.iter().any(|capability| capability.as_str() == "codecs")
    {
        Some(parse_codecs_spec(&location.directory, &location.directory.join("codecs.toml"))?)
    }
    else
    {
        None
    };
    let plugins = if capabilities.iter().any(|capability| capability.as_str() == "plugins")
    {
        Some(parse_plugins_spec(&location.directory, &location.directory.join("plugins.toml"))?)
    }
    else
    {
        None
    };
    let strategies = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "strategies")
    {
        Some(parse_strategies_spec(
            &location.directory.join("strategies.toml"),
        )?)
    }
    else
    {
        None
    };
    let shapes = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "package-shapes")
    {
        Some(parse_shapes_spec(&location.directory.join("shapes.toml"))?)
    }
    else
    {
        None
    };
    let content_categories = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "content-categories")
    {
        Some(parse_content_categories_spec(
            &location.directory.join("categories.toml"),
        )?)
    }
    else
    {
        None
    };
    let load_order = if capabilities.iter().any(|capability| capability.as_str() == "load-order")
    {
        Some(parse_load_order_spec(&location.directory.join("load-order.toml"))?)
    }
    else
    {
        None
    };
    let adopt = if capabilities.iter().any(|capability| capability.as_str() == "adopt")
    {
        Some(parse_adopt_spec(&location.directory.join("adopt.toml"))?)
    }
    else
    {
        None
    };
    let launch = if capabilities.iter().any(|capability| capability.as_str() == "launch")
    {
        Some(parse_launch_spec(&location.directory.join("launch.toml"))?)
    }
    else
    {
        None
    };
    let special_k = if capabilities.iter().any(|capability| capability.as_str() == "special-k")
    {
        Some(parse_special_k_spec(&location.directory.join("special-k.toml"))?)
    }
    else
    {
        None
    };
    let tool_package = if capabilities.iter().any(|capability| capability.as_str() == "tool-package")
    {
        let declared = plugins.as_ref().map(|spec| return spec.plugins.as_slice()).unwrap_or_default();
        Some(parse_tool_package_spec(&location.directory.join("tool-package.toml"), declared)?)
    }
    else
    {
        None
    };
    let graphics_overlays = if capabilities.iter().any(|capability| capability.as_str() == "graphics-overlays")
    {
        parse_graphics_overlays(&location.directory.join("graphics-overlays.toml"))?
    }
    else
    {
        Vec::new()
    };
    let depends = optional_string_list(table, "depends")?;
    let content_identity = package_content_identity(&location.directory)
        .map_err(|reason| format!("content identity: {reason}"))?;
    return Ok(LoadedPackage {
        version,
        contract,
        game,
        capabilities,
        extension_capabilities,
        metadata,
        readme,
        compatibility,
        hazards,
        deployment,
        conflicts,
        discovery,
        placement,
        saves,
        components,
        context_rules,
        dependencies,
        infrastructure,
        variants,
        bootstrap,
        diagnostics,
        codecs,
        plugins,
        strategies,
        shapes,
        content_categories,
        load_order,
        adopt,
        launch,
        special_k,
        tool_package,
        graphics_overlays,
        depends,
        content_identity,
    });
}
