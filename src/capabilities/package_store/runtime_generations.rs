//! The generations of one runtime in `infrastructure.toml`, told apart by what
//! an install holds, and the placement destinations a runtime's folders are.

use super::{
    LoadedPackage, optional_bool_flag, optional_string_list, optional_text, refuse_unknown_fields,
    required_text, validate_relative_destination,
};
use crate::model::DestinationId;

const GENERATION_FIELDS: [&str; 6] =
    ["id", "label", "markers", "bundled_plugin_prefix", "plugins_destination", "legacy"];

const DESTINATION_ROLES: [&str; 4] = ["plugins", "modules", "text", "saves"];

/// What a runtime's plugin answers when it names no generation.
const RESERVED_IDS: [&str; 2] = ["absent", "present"];

/// One generation of a runtime. Two generations share a loader and a folder, so
/// only their files say which one a game has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeGenerationSpec
{
    /// What the runtime's plugin answers when it finds this generation.
    pub(crate) id: String,
    /// What a person reads for it.
    pub(crate) label: String,
    /// Files relative to the runtime's folder whose presence proves it.
    pub(crate) markers: Vec<String>,
    /// How the file names of the plugins it ships begin. One of them in the
    /// plugin folder proves this generation too.
    pub(crate) bundled_plugin_prefix: Option<String>,
    /// Where this generation loads plugins from, when that is not where the
    /// package places them for the runtime.
    pub(crate) plugins_destination: Option<DestinationId>,
    /// The generation an installed runtime is taken for when nothing proves
    /// another, and whose layout a package follows that ships the runtime with
    /// plugins directly in its folder.
    pub(crate) legacy: bool,
}

/// The placement destinations a runtime's folders are. Where one is named, its
/// folder is the one the package places mods into, and it counts before the
/// folder the runtime entry gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RuntimeDestinations
{
    pub(crate) plugins: Option<DestinationId>,
    pub(crate) modules: Option<DestinationId>,
    pub(crate) text: Option<DestinationId>,
    pub(crate) saves: Option<DestinationId>,
}

/// Parse the `generation` tables of the runtime described by `table`.
pub(super) fn parse_generations(table: &toml::Table) -> Result<Vec<RuntimeGenerationSpec>, String>
{
    let Some(value) = table.get("generation") else
    {
        return Ok(Vec::new());
    };
    let Some(entries) = value.as_array() else
    {
        return Err("`generation` must be an array of tables".to_string());
    };
    let mut generations: Vec<RuntimeGenerationSpec> = Vec::new();
    for entry in entries
    {
        let Some(entry) = entry.as_table() else
        {
            return Err("`generation` entries must be tables".to_string());
        };
        let generation = parse_generation(entry)?;
        if generations.iter().any(|known| return known.id == generation.id)
        {
            return Err(format!("generation `{}` is declared more than once", generation.id));
        }
        if generation.legacy
            && let Some(other) = generations.iter().find(|known| return known.legacy)
        {
            return Err(format!(
                "generations `{}` and `{}` are both `legacy`; only one can be assumed when nothing proves another",
                other.id, generation.id
            ));
        }
        generations.push(generation);
    }
    let needs_extension = generations.iter().any(|known| return known.bundled_plugin_prefix.is_some());
    if needs_extension && !table.contains_key("plugin_extension")
    {
        return Err("a generation with `bundled_plugin_prefix` needs the runtime's `plugin_extension`".to_string());
    }
    return Ok(generations);
}

fn parse_generation(entry: &toml::Table) -> Result<RuntimeGenerationSpec, String>
{
    let id = required_text(entry, "id")?.trim().to_string();
    crate::model::validate_identifier("generation id", &id)?;
    let named = |reason: String| return format!("generation `{id}`: {reason}");
    if RESERVED_IDS.contains(&id.as_str())
    {
        return Err(named(format!(
            "the id must not be {}, which the plugin answers when it names no generation",
            RESERVED_IDS.join(" or ")
        )));
    }
    refuse_unknown_fields(entry, &GENERATION_FIELDS).map_err(named)?;
    let label = required_text(entry, "label").map_err(named)?.trim().to_string();
    if label.is_empty() || label.chars().any(char::is_control)
    {
        return Err(named("`label` must be a single line".to_string()));
    }
    let mut markers = Vec::new();
    for marker in optional_string_list(entry, "markers").map_err(named)?
    {
        let marker = marker.trim().to_string();
        if marker.is_empty()
        {
            return Err(named("`markers` has an empty entry".to_string()));
        }
        validate_relative_destination("marker", &marker).map_err(named)?;
        markers.push(marker);
    }
    let bundled_plugin_prefix = optional_text(entry, "bundled_plugin_prefix").map_err(named)?;
    if bundled_plugin_prefix.as_deref().is_some_and(|prefix| return prefix.contains(['/', '\\']))
    {
        return Err(named("`bundled_plugin_prefix` must be the start of a file name".to_string()));
    }
    let plugins_destination = destination(entry, "plugins_destination").map_err(named)?;
    let legacy = optional_bool_flag(entry, "legacy").map_err(named)?;
    return Ok(RuntimeGenerationSpec {
        label,
        markers,
        bundled_plugin_prefix,
        plugins_destination,
        legacy,
        id,
    });
}

/// Parse the `destinations` table of the runtime described by `table`.
pub(super) fn parse_destinations(table: &toml::Table) -> Result<RuntimeDestinations, String>
{
    let Some(value) = table.get("destinations") else
    {
        return Ok(RuntimeDestinations::default());
    };
    let Some(roles) = value.as_table() else
    {
        return Err("`destinations` must be a table of folder role and destination".to_string());
    };
    let named = |reason: String| return format!("`destinations`: {reason}");
    refuse_unknown_fields(roles, &DESTINATION_ROLES).map_err(named)?;
    return Ok(RuntimeDestinations {
        plugins: destination(roles, "plugins").map_err(named)?,
        modules: destination(roles, "modules").map_err(named)?,
        text: destination(roles, "text").map_err(named)?,
        saves: destination(roles, "saves").map_err(named)?,
    });
}

fn destination(table: &toml::Table, key: &str) -> Result<Option<DestinationId>, String>
{
    return optional_text(table, key)?
        .map(|text| return DestinationId::parse(&text))
        .transpose();
}

/// The destinations the runtimes of `package` name that its placement does not
/// declare. A generation has no other folder to fall back on, and a misspelled
/// name would leave its plugins where it never loads them.
pub(super) fn undeclared_destinations(package: &LoadedPackage) -> Vec<String>
{
    let mut reasons = Vec::new();
    let runtimes = package.infrastructure.iter().flat_map(|spec| return &spec.runtimes);
    for runtime in runtimes
    {
        let roles = &runtime.destinations;
        let of_generations = runtime
            .generations
            .iter()
            .filter_map(|generation| return generation.plugins_destination.as_ref());
        let named = [&roles.plugins, &roles.modules, &roles.text, &roles.saves]
            .into_iter()
            .flatten()
            .chain(of_generations);
        for id in named
        {
            let declared = package
                .placement
                .as_ref()
                .is_some_and(|placement| return placement.destinations.contains_key(id));
            if !declared
            {
                reasons.push(format!(
                    "runtime `{}` names destination `{}`, which the `[destinations]` of placement.toml does not declare",
                    runtime.name,
                    id.as_str()
                ));
            }
        }
    }
    return reasons;
}

#[cfg(test)]
mod tests;
