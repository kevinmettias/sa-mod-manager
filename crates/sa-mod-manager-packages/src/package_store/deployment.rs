//! `deployment.toml`: what deployment must leave alone.

use super::{KnownFields, parse_known_fields, required_extensible_strategy};
use crate::prelude::*;

/// How a run materializes files into the game folder, declared by
/// `deployment.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentSpec
{
    // strategy-selection: strategy
    pub strategy: crate::strategies::DeploymentStrategy,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["deployment"]),
    ("deployment", &["strategy"]),
];

pub(super) fn parse_deployment_spec(path: &Path) -> Result<DeploymentSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("deployment").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [deployment] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "deployment",
        &crate::strategies::DeploymentStrategy::ALL,
        crate::strategies::DeploymentStrategy::id,
        crate::strategies::DeploymentStrategy::Custom,
    )?;
    return Ok(DeploymentSpec { strategy });
}
