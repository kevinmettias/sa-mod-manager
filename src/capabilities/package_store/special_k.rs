//! `special-k.toml`: Special K as a wrapper DLL one game loads by itself.

use super::{KnownFields, LoadedPackage, parse_known_fields, required_text, validate_discovery_name};
use crate::prelude::*;

/// What a local install of Special K consists of for this game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpecialKSpec
{
    /// The file of the Special K folder that fits the game: 32 or 64 bit.
    pub(crate) payload: String,
    /// The name of a system DLL the game loads, under which it finds the wrapper.
    pub(crate) proxy: String,
    /// The settings file Special K reads for a wrapper of that name.
    pub(crate) config: String,
    /// What the settings file says when the manager writes it.
    pub(crate) settings: String,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[("", &["local"]), ("local", &["payload", "proxy", "config", "settings"])];

pub(super) fn parse_special_k_spec(path: &Path) -> Result<SpecialKSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let table = root
        .get("local")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| return format!("{} must have a [local] table", path.display()))?;
    let file_name = |field: &str| -> Result<String, String> {
        let name = required_text(table, field)?;
        validate_discovery_name(&format!("Special K {field}"), name)?;
        return Ok(name.to_string());
    };
    return Ok(SpecialKSpec {
        payload: file_name("payload")?,
        proxy: file_name("proxy")?,
        config: file_name("config")?,
        settings: required_text(table, "settings")?.to_string(),
    });
}

/// A game without a wrapper of its own has the one of a package it depends on.
pub(super) fn merge_special_k_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    if resolved.special_k.is_none()
    {
        resolved.special_k = dependencies.iter().find_map(|dependency| return dependency.special_k.clone());
    }
}
