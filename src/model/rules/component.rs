use crate::prelude::*;
use std::borrow::Cow;

/// An open component identity recognized in package content. Package
/// `components.toml` rules define recognition patterns and semantic roles;
/// user configuration may introduce any other valid component id.
/// open-identity: Component
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Component(Cow<'static, str>);

impl Component
{
    // Test-only fixture ids matching the bundled component-recognition rules.
    #[cfg(test)]
    pub(crate) const MODLOADER: Self = Self(Cow::Borrowed("modloader"));
    #[cfg(test)]
    pub(crate) const MODLOADER_CONTENT: Self = Self(Cow::Borrowed("modloader-content"));
    #[cfg(test)]
    pub(crate) const CLEO: Self = Self(Cow::Borrowed("cleo"));
    #[cfg(test)]
    pub(crate) const CLEO_TEXT: Self = Self(Cow::Borrowed("cleo-text"));
    #[cfg(test)]
    pub(crate) const CLEO_PLUGIN: Self = Self(Cow::Borrowed("cleo-plugin"));
    #[cfg(test)]
    pub(crate) const CLEO_MODULES: Self = Self(Cow::Borrowed("cleo-module"));
    #[cfg(test)]
    pub(crate) const CLEO_SAVES: Self = Self(Cow::Borrowed("cleo-save"));
    #[cfg(test)]
    pub(crate) const ASI: Self = Self(Cow::Borrowed("asi"));
    #[cfg(test)]
    pub(crate) const SCRIPTS: Self = Self(Cow::Borrowed("scripts"));
    #[cfg(test)]
    pub(crate) const IMG_REPLACEMENT: Self = Self(Cow::Borrowed("img-replacement"));
    #[cfg(test)]
    pub(crate) const SCRIPT_DATA: Self = Self(Cow::Borrowed("script-data"));

    /// A package-defined open component id from `components.toml` or config.
    pub(crate) fn custom(id: ComponentId) -> Self
    {
        return Self(Cow::Owned(id.as_str().to_string()));
    }

    /// Parse a configuration or package rule key to an open component id.
    /// Underscore spellings normalize to hyphenated identifiers.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        let normalized = key.trim().to_ascii_lowercase().replace('_', "-");
        return ComponentId::parse(&normalized).ok().map(Self::custom);
    }

    /// Stable package-facing key matching `components.toml` rule ids.
    pub(crate) fn key(&self) -> String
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
