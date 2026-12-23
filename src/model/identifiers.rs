// check-test-coverage: allow-untested The identifier types are exercised through the package store tests that validate manifests and reject bad identifiers.
//! Open, validated identifiers for games, packages, variants and capabilities.
//!
//! A closed enum is right for states the host itself owns (transaction state,
//! package outcome). Extensible domain identities are data: a package can
//! name a game the compiled host has never seen. Validation keeps them safe to
//! store, log and display. The compiled adapter bridge lives in the package
//! loader that tags packages, and `None` means a missing adapter, never a
//! silent fallback.

use crate::prelude::*;
use std::fmt;

/// A valid identifier: lowercase ASCII letters and digits, separated by
/// single hyphens; it starts and ends alphanumeric and is at most 64 bytes.
pub(crate) fn validate_identifier(kind: &str, text: &str) -> Result<(), String>
{
    if text.is_empty()
    {
        return Err(format!("{kind} is empty"));
    }
    if text.len() > 64
    {
        return Err(format!("{kind} `{text}` is longer than 64 characters"));
    }
    if text.starts_with('-') || text.ends_with('-') || text.contains("--")
    {
        return Err(format!("{kind} `{text}` must not have an empty segment"));
    }
    for character in text.chars()
    {
        if !(character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        {
            return Err(format!(
                "{kind} `{text}` contains `{character}`; use lowercase letters, digits and single hyphens"
            ));
        }
    }
    return Ok(());
}

macro_rules! open_identifier
{
    ($(#[$meta:meta])* $name:ident, $kind:literal) =>
    {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        pub(crate) struct $name(Box<str>);

        impl $name
        {
            /// Parse and validate a persistent identifier.
            pub(crate) fn parse(text: &str) -> Result<Self, String>
            {
                validate_identifier($kind, text)?;
                return Ok(Self(text.into()));
            }

            /// The identifier as stored. A value of this type is always valid.
            pub(crate) fn as_str(&self) -> &str
            {
                return &self.0;
            }
        }

        impl fmt::Display for $name
        {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
            {
                return formatter.write_str(&self.0);
            }
        }

        impl AsRef<str> for $name
        {
            fn as_ref(&self) -> &str
            {
                return &self.0;
            }
        }
    };
}

open_identifier!(
    /// A game identity, stable across installations and releases.
    /// open-identity: GameId
    GameId,
    "game id"
);

open_identifier!(
    /// A package identity (the directory name under a package root).
    /// open-identity: PackageId
    PackageId,
    "package id"
);

/// A variant identity: hyphenated segments separated by single dots, so
/// legacy ids such as `sa-1.0` remain valid alongside `iv-ce`.
pub(crate) fn validate_variant_identifier(kind: &str, text: &str) -> Result<(), String>
{
    if text.is_empty()
    {
        return Err(format!("{kind} is empty"));
    }
    if text.len() > 64
    {
        return Err(format!("{kind} `{text}` is longer than 64 characters"));
    }
    if text.starts_with('.') || text.ends_with('.') || text.contains("..")
    {
        return Err(format!("{kind} `{text}` must not have an empty segment"));
    }
    for segment in text.split('.')
    {
        validate_identifier(kind, segment)?;
    }
    return Ok(());
}

/// A game variant identity (`sa-1.0`, `iv-ce`, `gtav-enhanced`, ...).
/// open-identity: VariantId
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct VariantId(Box<str>);

impl VariantId
{
    /// Parse and validate a persistent identifier.
    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        validate_variant_identifier("variant id", text)?;
        return Ok(Self(text.into()));
    }

    /// The identifier as stored. A value of this type is always valid.
    pub(crate) fn as_str(&self) -> &str
    {
        return &self.0;
    }
}

impl fmt::Display for VariantId
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

impl AsRef<str> for VariantId
{
    fn as_ref(&self) -> &str
    {
        return &self.0;
    }
}

open_identifier!(
    /// A capability identity named in `package.toml` (`save-layout`, ...).
    /// open-identity: CapabilityId
    CapabilityId,
    "capability id"
);

/// A codec implementation identity (`gta-sa.radar-tiles`, `gta-v.save`):
/// dot-separated segments of lowercase kebab-case.
/// open-identity: CodecId
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct CodecId(Box<str>);

impl CodecId
{
    /// Parse a codec id: dot-separated segments of lowercase kebab-case.
    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        if text.is_empty() || text.len() > 96
        {
            return Err(format!("codec id `{text}` must be 1 to 96 characters"));
        }
        if text.starts_with('.') || text.ends_with('.') || text.contains("..")
        {
            return Err(format!("codec id `{text}` must not have an empty segment"));
        }
        for segment in text.split('.')
        {
            if segment.is_empty()
            {
                return Err(format!("codec id `{text}` must not have an empty segment"));
            }
            validate_identifier("codec id", segment)
                .map_err(|_| format!("codec id `{text}` has an invalid segment `{segment}`"))?;
        }
        return Ok(Self(text.into()));
    }

    /// The part before the first dot (the whole id when it has no dot).
    pub(crate) fn namespace(&self) -> &str
    {
        return self.0.split_once('.').map_or(&self.0, |(namespace, _)| namespace);
    }

    /// The part after the first dot (the whole id when it has no dot).
    pub(crate) fn name(&self) -> &str
    {
        return self.0.split_once('.').map_or(&self.0, |(_, name)| name);
    }

    pub(crate) fn as_str(&self) -> &str
    {
        return &self.0;
    }
}

impl fmt::Display for CodecId
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

open_identifier!(
    /// A package-defined content component identity.
    /// open-identity: ComponentId
    ComponentId,
    "component id"
);

/// A package-defined placement destination identity. Target-kind keys use
/// underscores (`cleo_text`, `direct-managed`), so it allows `_` as well as
/// lowercase letters, digits and single hyphens.
/// open-identity: DestinationId
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct DestinationId(Box<str>);

impl DestinationId
{
    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        if text.is_empty() || text.len() > 64
        {
            return Err(format!("destination id `{text}` must be 1 to 64 characters"));
        }
        if text.starts_with('-') || text.ends_with('-') || text.starts_with('_') || text.ends_with('_')
        {
            return Err(format!("destination id `{text}` must start and end alphanumeric"));
        }
        if text.contains("--") || text.contains("__")
        {
            return Err(format!("destination id `{text}` must not have an empty segment"));
        }
        for character in text.chars()
        {
            if !(character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-'
                || character == '_')
            {
                return Err(format!(
                    "destination id `{text}` contains `{character}`; use lowercase letters, digits, `-` or `_`"
                ));
            }
        }
        return Ok(Self(text.into()));
    }

    pub(crate) fn as_str(&self) -> &str
    {
        return &self.0;
    }
}

impl fmt::Display for DestinationId
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

impl AsRef<str> for DestinationId
{
    fn as_ref(&self) -> &str
    {
        return &self.0;
    }
}

open_identifier!(
    /// A strategy identity a package policy or package-contributed strategy
    /// declares (`copy`, `link`, or a package's custom id).
    /// open-identity: StrategyId
    StrategyId,
    "strategy id"
);
