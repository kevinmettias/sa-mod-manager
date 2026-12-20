use crate::prelude::*;
use std::borrow::Cow;

/// An open component identity recognized in package content. Built-in keys
/// name families the host's detectors emit; package `components.toml` rules and
/// user configuration may introduce any other valid component id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Component(Cow<'static, str>);

impl Component
{
    pub(crate) const MODLOADER: Self = Self(Cow::Borrowed("modloader"));
    pub(crate) const MODLOADER_CONTENT: Self = Self(Cow::Borrowed("modloader-content"));
    pub(crate) const CLEO: Self = Self(Cow::Borrowed("cleo"));
    pub(crate) const CLEO_TEXT: Self = Self(Cow::Borrowed("cleo-text"));
    pub(crate) const CLEO_PLUGIN: Self = Self(Cow::Borrowed("cleo-plugin"));
    pub(crate) const CLEO_MODULES: Self = Self(Cow::Borrowed("cleo-module"));
    pub(crate) const CLEO_SAVES: Self = Self(Cow::Borrowed("cleo-save"));
    pub(crate) const ASI: Self = Self(Cow::Borrowed("asi"));
    pub(crate) const SCRIPTS: Self = Self(Cow::Borrowed("scripts"));
    pub(crate) const IMG_REPLACEMENT: Self = Self(Cow::Borrowed("img-replacement"));
    pub(crate) const SCRIPT_DATA: Self = Self(Cow::Borrowed("script-data"));
    pub(crate) const DATA: Self = Self(Cow::Borrowed("data"));
    pub(crate) const MODELS: Self = Self(Cow::Borrowed("models"));
    pub(crate) const TEXT: Self = Self(Cow::Borrowed("text"));
    pub(crate) const ANIM: Self = Self(Cow::Borrowed("anim"));
    pub(crate) const AUDIO: Self = Self(Cow::Borrowed("audio"));

    /// A package-defined open component id from `components.toml` or config.
    pub(crate) fn custom(id: ComponentId) -> Self
    {
        return Self(Cow::Owned(id.as_str().to_string()));
    }

    /// Resolve a configuration or package rule key to a component. Known
    /// spellings canonicalize to the built-in key; any other valid component
    /// id stays an open key.
    pub(crate) fn from_key(key: &str) -> Option<Self>
    {
        let lower = key.trim().to_ascii_lowercase();
        return match lower.as_str()
        {
            "modloader" => Some(Self::MODLOADER),
            "modloader_content" | "modloader-content" => Some(Self::MODLOADER_CONTENT),
            "cleo" => Some(Self::CLEO),
            "cleo_text" | "cleo-text" => Some(Self::CLEO_TEXT),
            "cleo_plugin" | "cleo-plugin" | "cleo_plugins" => Some(Self::CLEO_PLUGIN),
            "cleo_module" | "cleo-module" | "cleo_modules" => Some(Self::CLEO_MODULES),
            "cleo_save" | "cleo-save" | "cleo_saves" => Some(Self::CLEO_SAVES),
            "asi" => Some(Self::ASI),
            "scripts" | "script" => Some(Self::SCRIPTS),
            "img" | "img_replacement" | "img-replacement" => Some(Self::IMG_REPLACEMENT),
            "script_data" | "script-data" => Some(Self::SCRIPT_DATA),
            "data" => Some(Self::DATA),
            "models" => Some(Self::MODELS),
            "text" => Some(Self::TEXT),
            "anim" => Some(Self::ANIM),
            "audio" => Some(Self::AUDIO),
            _ => ComponentId::parse(&lower).ok().map(Self::custom),
        };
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
        return match self.0.as_ref()
        {
            "modloader" => write!(f, "modloader runtime"),
            "modloader-content" => write!(f, "modloader content"),
            "cleo" => write!(f, "CLEO"),
            "cleo-text" => write!(f, "CLEO text"),
            "cleo-plugin" => write!(f, "CLEO plugin"),
            "cleo-module" => write!(f, "CLEO module"),
            "cleo-save" => write!(f, "CLEO save data"),
            "asi" => write!(f, "ASI plugin"),
            "scripts" => write!(f, "script folder content"),
            "img-replacement" => write!(f, "IMG/DFF/TXD replacement"),
            "script-data" => write!(f, "script data"),
            "data" => write!(f, "data files"),
            "models" => write!(f, "models"),
            "text" => write!(f, "text/GXT"),
            "anim" => write!(f, "animation"),
            "audio" => write!(f, "audio"),
            other => f.write_str(other),
        };
    }
}
