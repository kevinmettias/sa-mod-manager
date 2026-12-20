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
