//! `conflicts.toml`: which overlaps between mods do not matter.

use super::{KnownFields, parse_known_fields, required_extensible_strategy};
use crate::prelude::*;

/// How the game's loader resolves two mods sharing one asset, declared by
/// `conflicts.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictsSpec
{
    // strategy-selection: strategy
    pub strategy: crate::strategies::ConflictStrategy,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["conflicts"]),
    ("conflicts", &["strategy"]),
];

pub(super) fn parse_conflicts_spec(path: &Path) -> Result<ConflictsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("conflicts").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [conflicts] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "conflicts",
        &crate::strategies::ConflictStrategy::ALL,
        crate::strategies::ConflictStrategy::id,
        crate::strategies::ConflictStrategy::Custom,
    )?;
    return Ok(ConflictsSpec { strategy });
}
