use crate::prelude::*;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum Component
{
    /// A package-defined open component id from `components.toml`.
    Custom(ComponentId),
    ModLoader,
    ModLoaderContent,
    Cleo,
    CleoText,
    CleoPlugin,
    CleoModules,
    CleoSaves,
    Asi,
    /// Script files that belong in a game's script folder rather than beside the
    /// executable, for example GTA IV ScriptHookDotNet `*.net.dll` scripts.
    Scripts,
    ImgReplacement,
    ScriptData,
    Data,
    Models,
    Text,
    Anim,
    Audio,
}

impl Component
{
    /// Stable package-facing key matching `components.toml` rule ids.
    pub(crate) fn key(&self) -> String
    {
        return match self
        {
            Component::ModLoader => "modloader".to_string(),
            Component::ModLoaderContent => "modloader-content".to_string(),
            Component::Cleo => "cleo".to_string(),
            Component::CleoText => "cleo-text".to_string(),
            Component::CleoPlugin => "cleo-plugin".to_string(),
            Component::CleoModules => "cleo-module".to_string(),
            Component::CleoSaves => "cleo-save".to_string(),
            Component::Asi => "asi".to_string(),
            Component::Scripts => "scripts".to_string(),
            Component::ImgReplacement => "img-replacement".to_string(),
            Component::ScriptData => "script-data".to_string(),
            Component::Data => "data".to_string(),
            Component::Models => "models".to_string(),
            Component::Text => "text".to_string(),
            Component::Anim => "anim".to_string(),
            Component::Audio => "audio".to_string(),
            Component::Custom(id) => id.as_str().to_string(),
        };
    }
}

impl fmt::Display for Component
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self {
            Component::ModLoader => write!(f, "modloader runtime"),
            Component::ModLoaderContent => write!(f, "modloader content"),
            Component::Cleo => write!(f, "CLEO"),
            Component::CleoText => write!(f, "CLEO text"),
            Component::CleoPlugin => write!(f, "CLEO plugin"),
            Component::CleoModules => write!(f, "CLEO module"),
            Component::CleoSaves => write!(f, "CLEO save data"),
            Component::Asi => write!(f, "ASI plugin"),
            Component::Scripts => write!(f, "script folder content"),
            Component::ImgReplacement => write!(f, "IMG/DFF/TXD replacement"),
            Component::ScriptData => write!(f, "script data"),
            Component::Data => write!(f, "data files"),
            Component::Models => write!(f, "models"),
            Component::Text => write!(f, "text/GXT"),
            Component::Anim => write!(f, "animation"),
            Component::Audio => write!(f, "audio"),
            Component::Custom(id) => write!(f, "{id}"),
        };
    }
}
