//! `load-order.toml`: rules that place mods before or after others.

use super::{KnownFields, parse_known_fields, required_extensible_strategy};
use crate::prelude::*;

/// Ordering policy a package declares for its game's mods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadOrderSpec
{
    /// `profile` orders by the profile's load order then id; `alphabetical`
    /// orders enabled mods by id alone.
    // strategy-selection: strategy
    pub strategy: crate::strategies::LoadOrderStrategy,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["load_order"]),
    ("load_order", &["strategy"]),
];

pub(super) fn parse_load_order_spec(path: &Path) -> Result<LoadOrderSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("load_order").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [load_order] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "load-order",
        &crate::strategies::LoadOrderStrategy::ALL,
        crate::strategies::LoadOrderStrategy::policy_id,
        crate::strategies::LoadOrderStrategy::Custom,
    )?;
    return Ok(LoadOrderSpec { strategy });
}
