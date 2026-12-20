use crate::prelude::*;
use std::borrow::Cow;

/// An open destination key for a planned install target. Built-in keys name
/// the host's own routing defaults; package placement maps and wrap manifests
/// may introduce any other key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TargetKind(Cow<'static, str>);

impl TargetKind
{
    /// Package ModLoader content routed through the game's loader tree.
    pub(crate) const MODLOADER: Self = Self(Cow::Borrowed("modloader"));
    /// CLEO scripts (`.cs`/`.cs4`/`.cs3`) that live directly in `CLEO/`.
    pub(crate) const CLEO: Self = Self(Cow::Borrowed("cleo"));
    /// CLEO text (`.fxt`) that belongs in `CLEO/cleo_text/`.
    pub(crate) const CLEO_TEXT: Self = Self(Cow::Borrowed("cleo_text"));
    /// CLEO5 plugin modules (`.cleo`) that load from `CLEO/cleo_plugins/`.
    pub(crate) const CLEO_PLUGIN: Self = Self(Cow::Borrowed("cleo_plugins"));
    /// CLEO script modules reached via the `modules:` path prefix, in
    /// `CLEO/cleo_modules/`.
    pub(crate) const CLEO_MODULES: Self = Self(Cow::Borrowed("cleo_modules"));
    /// CLEO per-script save data in `CLEO/cleo_saves/` — runtime user data.
    pub(crate) const CLEO_SAVES: Self = Self(Cow::Borrowed("cleo_saves"));
    /// ASI plugins loaded from a game's plugin folder or root.
    pub(crate) const ASI: Self = Self(Cow::Borrowed("asi"));
    /// Scripts that load from a game's script folder (GTA IV `scripts/`, e.g.
    /// ScriptHookDotNet `*.net.dll`).
    pub(crate) const SCRIPTS: Self = Self(Cow::Borrowed("scripts"));
    /// Runtime-layer files the plan never auto-copies.
    pub(crate) const BOOTSTRAP: Self = Self(Cow::Borrowed("bootstrap"));
    /// Loose files copied to the game root or a declared destination.
    pub(crate) const DIRECT_MANAGED: Self = Self(Cow::Borrowed("direct-managed"));

    /// A package-defined open destination key from placement data or a wrap
    /// manifest.
    pub(crate) fn custom(id: DestinationId) -> Self
    {
        return Self(Cow::Owned(id.as_str().to_string()));
    }

    /// The stable key this kind serializes as.
    pub(crate) fn key(&self) -> &str
    {
        return self.0.as_ref();
    }
}

impl fmt::Display for TargetKind
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return f.write_str(self.key());
    }
}
