//! What a runtime entry in `infrastructure.toml` is and which host mechanisms
//! it asks for: the open kind id, its capabilities and the roles it loads.

use super::{InfrastructureRuntimeSpec, PackageOutcome, PackageRecord, optional_string_list};
use crate::model::{RuntimeCapability, RuntimeKind, Severity};
use crate::prelude::*;

/// The parsed identity fields of one runtime entry.
pub(super) struct RuntimeIdentity
{
    pub(super) kind: RuntimeKind,
    pub(super) capabilities: Vec<RuntimeCapability>,
    pub(super) load_roles: Vec<String>,
    pub(super) missing_severity: Option<Severity>,
}

/// Parse `kind`, `capabilities`, `load_roles` and `missing_severity` of the
/// runtime `name`.
pub(super) fn parse(
    path: &Path,
    table: &toml::Table,
    name: &str,
) -> Result<RuntimeIdentity, String>
{
    let kind = RuntimeKind::parse(super::required_text(table, "kind")?)
        .map_err(|reason| format!("{} runtime `{name}`: {reason}", path.display()))?;
    let mut capabilities = Vec::new();
    for id in optional_string_list(table, "capabilities")?
    {
        let Some(capability) = RuntimeCapability::from_id(id.trim()) else
        {
            return Err(format!(
                "{} runtime `{name}` capability `{id}` is not supported; use {}",
                path.display(),
                RuntimeCapability::ALL.map(RuntimeCapability::id).join(" or ")
            ));
        };
        if capabilities.contains(&capability)
        {
            return Err(format!(
                "{} runtime `{name}` lists capability `{id}` more than once",
                path.display()
            ));
        }
        capabilities.push(capability);
    }
    let mut load_roles = Vec::new();
    for role in optional_string_list(table, "load_roles")?
    {
        let role = role.trim().to_string();
        if role.is_empty()
            || !role
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        {
            return Err(format!(
                "{} runtime `{name}` load role `{role}` must be a lowercase component role",
                path.display()
            ));
        }
        if !load_roles.contains(&role)
        {
            load_roles.push(role);
        }
    }
    let missing_severity = match table.get("missing_severity")
    {
        None => None,
        Some(value) =>
        {
            let Some(severity) = value.as_str().and_then(|id| Severity::from_id(id.trim())) else
            {
                return Err(format!(
                    "{} runtime `{name}` missing_severity must be error, warning or info",
                    path.display()
                ));
            };
            Some(severity)
        }
    };
    return Ok(RuntimeIdentity { kind, capabilities, load_roles, missing_severity });
}

/// Which runtime claimed each kind and capability. Each has one owner: the
/// host looks a runtime up by capability and reports it by kind.
#[derive(Default)]
pub(super) struct RuntimeOwners
{
    claims: BTreeMap<String, String>,
}

impl RuntimeOwners
{
    /// Record what the runtime `name` claims, refusing a second owner.
    pub(super) fn claim(
        &mut self,
        path: &Path,
        name: &str,
        kind: &RuntimeKind,
        capabilities: &[RuntimeCapability],
    ) -> Result<(), String>
    {
        for claim in claims_of(kind, capabilities)
        {
            if let Some(other) = self.claims.insert(claim.clone(), name.to_string())
            {
                return Err(format!(
                    "{} declares runtime {claim} more than once (`{other}` and `{name}`)",
                    path.display()
                ));
            }
        }
        return Ok(());
    }
}

/// Give each runtime without a `capabilities` field what its kind stands for:
/// the capabilities of the shared content category with the same id. Packages
/// written before the field existed chose the mechanism by kind alone, and
/// would otherwise lose it without a word. An empty list still asks for none.
pub(super) fn imply_capabilities_of_kind(records: &mut BTreeMap<String, PackageRecord>)
{
    let mut of_kind: BTreeMap<String, Vec<RuntimeCapability>> = BTreeMap::new();
    for record in records.values()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        for rule in package.shared_content_categories().iter().flat_map(|spec| return &spec.rules)
        {
            of_kind
                .entry(rule.id.as_str().to_string())
                .or_insert_with(|| return rule.capabilities.clone());
        }
    }
    for record in records.values_mut()
    {
        let PackageOutcome::Loaded(package) = &mut record.outcome else
        {
            continue;
        };
        let Some(spec) = package.infrastructure.as_mut() else
        {
            continue;
        };
        let mut owned: Vec<RuntimeCapability> =
            spec.runtimes.iter().flat_map(|runtime| return runtime.capabilities.clone()).collect();
        for runtime in spec.runtimes.iter_mut().filter(|runtime| return runtime.lists_no_capabilities)
        {
            for capability in of_kind.get(runtime.kind.id()).into_iter().flatten().copied()
            {
                if owned.contains(&capability) || !has_fields_for(runtime, capability)
                {
                    continue;
                }
                owned.push(capability);
                runtime.capabilities.push(capability);
                runtime.lists_no_capabilities = false;
            }
        }
    }
    return;
}

/// Whether the entry names the folders the host needs for `capability`.
fn has_fields_for(runtime: &InfrastructureRuntimeSpec, capability: RuntimeCapability) -> bool
{
    return match capability
    {
        RuntimeCapability::FolderPriorities => true,
        RuntimeCapability::ScriptInventory =>
        {
            runtime.plugins_folder.is_some() && runtime.modules_folder.is_some()
        }
    };
}

/// The names a runtime holds alone: its kind and each of its capabilities.
pub(super) fn claims_of(kind: &RuntimeKind, capabilities: &[RuntimeCapability]) -> Vec<String>
{
    let mut claims = vec![format!("kind `{kind}`")];
    claims.extend(capabilities.iter().map(|capability| format!("capability `{capability}`")));
    return claims;
}

#[cfg(test)]
mod tests;
