use crate::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TargetKind
{
    /// A package-defined open destination key from placement data or a wrap
    /// manifest.
    Custom(DestinationId),
    ModLoader,
    /// CLEO scripts (`.cs`/`.cs4`/`.cs3`) that live directly in `CLEO/`.
    Cleo,
    /// CLEO text (`.fxt`) that belongs in `CLEO/cleo_text/`.
    CleoText,
    /// CLEO5 plugin modules (`.cleo`) that load from `CLEO/cleo_plugins/`.
    CleoPlugin,
    /// CLEO script modules reached via the `modules:` path prefix, in
    /// `CLEO/cleo_modules/`.
    CleoModules,
    /// CLEO per-script save data in `CLEO/cleo_saves/` — runtime user data.
    CleoSaves,
    Asi,
    /// Scripts that load from a game's script folder (GTA IV `scripts/`, e.g.
    /// ScriptHookDotNet `*.net.dll`).
    Scripts,
    Bootstrap,
    DirectManaged,
}

impl fmt::Display for TargetKind
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self {
            TargetKind::ModLoader => write!(f, "modloader"),
            TargetKind::Cleo => write!(f, "cleo"),
            TargetKind::CleoText => write!(f, "cleo_text"),
            TargetKind::CleoPlugin => write!(f, "cleo_plugins"),
            TargetKind::CleoModules => write!(f, "cleo_modules"),
            TargetKind::CleoSaves => write!(f, "cleo_saves"),
            TargetKind::Asi => write!(f, "asi"),
            TargetKind::Scripts => write!(f, "scripts"),
            TargetKind::Bootstrap => write!(f, "bootstrap"),
            TargetKind::DirectManaged => write!(f, "direct-managed"),
            TargetKind::Custom(id) => write!(f, "{id}"),
        };
    }
}
