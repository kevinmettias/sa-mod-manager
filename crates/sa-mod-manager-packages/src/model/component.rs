use crate::prelude::*;
use std::borrow::Cow;

/// An open component identity recognized in package content. Package
/// `components.toml` rules define recognition patterns and semantic roles;
/// user configuration may introduce any other valid component id.
/// open-identity: Component
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Component(Cow<'static, str>);

impl Component
{
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) const fn named(id: &'static str) -> Self
    {
        return Self(Cow::Borrowed(id));
    }

    /// A package-defined open component id from `components.toml` or config.
    pub fn custom(id: ComponentId) -> Self
    {
        return Self(Cow::Owned(id.as_str().to_string()));
    }

    /// Parse a configuration or package rule key to an open component id.
    /// Underscore spellings normalize to hyphenated identifiers.
    pub fn from_key(key: &str) -> Option<Self>
    {
        let normalized = key.trim().to_ascii_lowercase().replace('_', "-");
        return ComponentId::parse(&normalized).ok().map(Self::custom);
    }

    /// Stable package-facing key matching `components.toml` rule ids.
    pub fn key(&self) -> String
    {
        return self.0.to_string();
    }
}

impl fmt::Display for Component
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return f.write_str(self.0.as_ref());
    }
}
