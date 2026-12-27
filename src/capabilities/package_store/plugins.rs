//! `plugins.toml`: the operations a package's own code implements.

use super::{
    ArchiveFormatSpec, KnownFields, LoadedPackage, archive_formats, is_webassembly_binary,
    nearest_name, optional_string_list, parse_known_fields, required_text,
    validate_relative_destination,
};
use crate::capabilities::PluginOperation;
use crate::prelude::*;
use sa_mod_manager_plugin_contract::MODULE_CONTRACT;

/// An executable plugin module a package declares for named host operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalPluginSpec
{
    pub(crate) id: CodecId,
    pub(crate) module: String,
    pub(crate) contract: String,
    pub(crate) operations: Vec<String>,
    #[serde(skip_serializing)]
    pub(crate) module_path: PathBuf,
}

impl ExternalPluginSpec
{
    /// Whether this plugin declares the typed host operation it is asked to
    /// execute. Package declarations are validated against the same vocabulary
    /// so a manifest spelling and host dispatch cannot drift apart.
    pub(crate) fn declares_operation(
        &self,
        operation: crate::capabilities::PluginOperation,
    ) -> bool
    {
        return self
            .operations
            .iter()
            .any(|declared| return declared == operation.id());
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct PluginsSpec
{
    pub(crate) plugins: Vec<ExternalPluginSpec>,
    /// The archive files each plugin with `archive_format` handles.
    pub(crate) archive_formats: Vec<ArchiveFormatSpec>,
}

pub(super) fn merge_plugins_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.plugins.is_some();
    let mut spec = resolved.plugins.take().unwrap_or_default();
    let mut ids: BTreeSet<CodecId> = spec.plugins.iter().map(|item| item.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(plugins) = &dependency.plugins else
        {
            continue;
        };
        for plugin in &plugins.plugins
        {
            if ids.insert(plugin.id.clone())
            {
                spec.plugins.push(plugin.clone());
            }
        }
    }
    let inherited: Vec<&PluginsSpec> =
        dependencies.iter().filter_map(|dependency| return dependency.plugins.as_ref()).collect();
    spec.archive_formats = archive_formats::with_dependency_formats(&spec.archive_formats, &inherited);
    resolved.plugins = (declared || !spec.plugins.is_empty()).then_some(spec);
}

pub(super) fn same_plugin(left: &ExternalPluginSpec, right: &ExternalPluginSpec) -> bool
{
    return left.id == right.id
        && left.module == right.module
        && left.contract == right.contract
        && left.module_path == right.module_path;
}

/// Whether the named operation is one the host resolves per file, so several
/// plugins of a package and its dependencies may declare it.
pub(super) fn may_several_plugins_declare(operation: &str) -> bool
{
    return crate::capabilities::PluginOperation::from_id(operation)
        .is_some_and(|known| return known.allows_several_plugins());
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["plugin"]),
    ("plugin", &["id", "module", "contract", "operations", "archive_extensions"]),
];

pub(super) fn parse_plugins_spec(directory: &Path, path: &Path) -> Result<PluginsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("plugin").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[plugin]] entries", path.display()));
    };
    let mut plugins = Vec::with_capacity(entries.len());
    let mut archive_formats: Vec<ArchiveFormatSpec> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut operation_owners: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a plugin that is not a table", path.display()));
        };
        let id_text = required_text(table, "id")?;
        let id = CodecId::parse(id_text).map_err(|reason| format!("plugin {reason}"))?;
        if !seen.insert(id.as_str().to_string())
        {
            return Err(format!("plugin `{id}` is declared twice"));
        }
        let module = required_text(table, "module")?.replace('\\', "/");
        validate_relative_destination("plugin", &module)?;
        if module.trim_matches('/').is_empty() || module.trim_matches('/') == "."
        {
            return Err(format!("plugin `{id}` module must name a file"));
        }
        let module_path = directory.join(&module);
        if !module_path.is_file()
        {
            return Err(format!("plugin `{id}` module `{module}` is not a file in the package"));
        }
        if !is_webassembly_binary(&module_path)?
        {
            return Err(format!("plugin `{id}` module `{module}` is not a WebAssembly 1.0 binary"));
        }
        let contract = required_text(table, "contract")?.to_string();
        MODULE_CONTRACT.check(&contract).map_err(|reason| return format!("plugin `{id}` {reason}"))?;
        let operations = optional_string_list(table, "operations")?;
        if operations.is_empty()
        {
            return Err(format!("plugin `{id}` must declare at least one operation"));
        }
        for operation in &operations
        {
            if PluginOperation::from_id(operation).is_none()
            {
                let known = PluginOperation::ALL.iter().map(|operation| return operation.id());
                return Err(format!(
                    "plugin `{id}` operation `{operation}` is not one the program asks for; the nearest is `{}`",
                    nearest_name(operation, known).unwrap_or("")
                ));
            }
            if may_several_plugins_declare(operation)
            {
                continue;
            }
            if let Some(other) = operation_owners.get(operation)
            {
                return Err(format!(
                    "plugin operation `{operation}` is declared by both `{other}` and `{id}`"
                ));
            }
            operation_owners.insert(operation.clone(), id.as_str().to_string());
        }
        if let Some(format) = archive_formats::parse_archive_format(table, &id, &operations)?
        {
            archive_formats::add_package_format(&mut archive_formats, format)?;
        }
        plugins.push(ExternalPluginSpec {
            id,
            module,
            contract,
            operations,
            module_path,
        });
    }
    return Ok(PluginsSpec { plugins, archive_formats });
}
