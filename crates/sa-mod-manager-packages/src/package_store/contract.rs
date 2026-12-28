//! The versions a package states: the host contract it was written for, its own version, and the
//! versions of the packages it depends on.

use super::KNOWN_ENVELOPE_KEYS;
use crate::prelude::*;
use sa_mod_manager_plugin_contract::{ContractVersion, PACKAGE_CONTRACT};

pub(super) enum ContractCheckFailure
{
    Rejected { reason: String },
    Skew { package_contract: String, host_contract: String },
}

/// Whether data written against `contract` is made for a later manager than this one, which can
/// still read it without what the later one added.
pub(super) fn is_later_contract(contract: &str) -> bool
{
    return ContractVersion::parse(contract)
        .is_ok_and(|stated| return PACKAGE_CONTRACT.reads(stated) && stated > PACKAGE_CONTRACT);
}

/// A loaded package version: numeric `MAJOR.MINOR` or `MAJOR.MINOR.PATCH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PackageVersion
{
    major: u64,
    minor: u64,
    patch: u64,
}

impl PackageVersion
{
    pub(super) fn parse(text: &str) -> Result<Self, String>
    {
        let parts: Vec<&str> = text.split('.').collect();
        if parts.len() < 2 || parts.len() > 3
        {
            return Err(format!("version `{text}` is not MAJOR.MINOR[.PATCH]"));
        }
        let mut numbers = [0u64; 3];
        for (index, part) in parts.iter().enumerate()
        {
            if part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
            {
                return Err(format!("version `{text}` has a non-numeric part `{part}`"));
            }
            let Ok(number) = part.parse::<u64>() else
            {
                return Err(format!("version `{text}` has an out-of-range part `{part}`"));
            };
            if index == 0
            {
                numbers[0] = number;
            }
            else if index == 1
            {
                numbers[1] = number;
            }
            else
            {
                numbers[2] = number;
            }
        }
        return Ok(Self {
            major: numbers[0],
            minor: numbers[1],
            patch: numbers[2],
        });
    }
}

#[derive(Clone, Copy)]
pub(super) enum VersionOp
{
    GreaterOrEqual,
    Greater,
    LessOrEqual,
    Less,
    Equal,
}

impl VersionOp
{
    pub(super) fn parse(text: &str) -> Option<Self>
    {
        // dispatch-table: allow: version requirement operator grammar
        return match text
        {
            ">=" => Some(VersionOp::GreaterOrEqual),
            ">" => Some(VersionOp::Greater),
            "<=" => Some(VersionOp::LessOrEqual),
            "<" => Some(VersionOp::Less),
            "=" => Some(VersionOp::Equal),
            _ => None,
        };
    }

    pub(super) fn label(self) -> &'static str
    {
        return match self
        {
            VersionOp::GreaterOrEqual => ">=",
            VersionOp::Greater => ">",
            VersionOp::LessOrEqual => "<=",
            VersionOp::Less => "<",
            VersionOp::Equal => "=",
        };
    }

    pub(super) fn accepts(self, actual: PackageVersion, required: PackageVersion) -> bool
    {
        return match self
        {
            VersionOp::GreaterOrEqual => actual >= required,
            VersionOp::Greater => actual > required,
            VersionOp::LessOrEqual => actual <= required,
            VersionOp::Less => actual < required,
            VersionOp::Equal => actual == required,
        };
    }
}

/// One `depends` entry: a package id, optionally followed by a version
/// requirement such as `renderware >= 1.2.0`.
pub(super) struct PackageDependency
{
    pub(super) id: String,
    pub(super) requirement: Option<(VersionOp, PackageVersion, String)>,
}

pub(super) fn parse_dependency(text: &str) -> Result<PackageDependency, String>
{
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let (id_text, requirement) = match tokens.as_slice()
    {
        [id] => (*id, None),
        [id, op, version] =>
        {
            let Some(op) = VersionOp::parse(*op) else
            {
                return Err(format!(
                    "dependency `{text}` has unknown version operator `{op}`"
                ));
            };
            let parsed_version = PackageVersion::parse(version)
                .map_err(|reason| format!("dependency `{text}`: {reason}"))?;
            (*id, Some((op, parsed_version, (*version).to_string())))
        }
        _ => return Err(format!("dependency `{text}` must be `id` or `id <op> <version>`")),
    };
    PackageId::parse(id_text)?;
    return Ok(PackageDependency {
        id: id_text.to_string(),
        requirement,
    });
}

pub(super) fn dependency_ids(depends: &[String]) -> Vec<String>
{
    let mut ids = Vec::new();
    for text in depends
    {
        if let Ok(dependency) = parse_dependency(text)
        {
            ids.push(dependency.id);
        }
    }
    return ids;
}

pub(super) fn check_contract(table: &toml::Table) -> Result<(), ContractCheckFailure>
{
    let Some(contract_text) = table.get("contract").and_then(toml::Value::as_str) else
    {
        return Err(ContractCheckFailure::Rejected {
            reason: "field `contract` must be a string".to_string(),
        });
    };
    let package_version = ContractVersion::parse(contract_text).map_err(|reason| {
        ContractCheckFailure::Rejected {
            reason: format!("invalid contract `{contract_text}`: {reason}"),
        }
    })?;
    if !PACKAGE_CONTRACT.reads(package_version)
    {
        return Err(ContractCheckFailure::Skew {
            package_contract: contract_text.to_string(),
            host_contract: PACKAGE_CONTRACT.to_string(),
        });
    }
    if package_version == PACKAGE_CONTRACT
    {
        for key in table.keys()
        {
            if !KNOWN_ENVELOPE_KEYS.contains(&key.as_str())
            {
                return Err(ContractCheckFailure::Rejected {
                    reason: format!("unknown key `{key}` under contract {PACKAGE_CONTRACT}"),
                });
            }
        }
    }
    return Ok(());
}
