use crate::prelude::*;
use std::borrow::Cow;

/// An open destination key for a planned install target. Built-in keys name
/// the host's own routing defaults; package placement maps and wrap manifests
/// may introduce any other key.
/// open-identity: TargetKind
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TargetKind(Cow<'static, str>);

impl TargetKind
{
    /// Runtime-layer files the plan never auto-copies.
    // engine-member: allow: engine-wide bootstrap routing state
    pub(crate) const BOOTSTRAP: Self = Self(Cow::Borrowed("bootstrap"));
    /// Loose files copied to the game root or a declared destination.
    // engine-member: allow: engine-wide direct-managed destination state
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
