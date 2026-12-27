//! Where a component rule sends a file: a folder a package names, or a mechanism of the host.

use crate::prelude::*;

/// The typed placement strategy a candidate carries. The identity is an open
/// strategy id: engine mechanisms have fixed ids, while content routes come
/// from the loaded package's `components.toml` (`strategy = "..."`). The
/// report label is presentation only and never participates in routing or
/// equality.
/// open-identity: TargetStrategy
#[derive(Clone, Debug)]
pub struct TargetStrategy
{
    id: std::borrow::Cow<'static, str>,
    destination: Option<std::borrow::Cow<'static, str>>,
    bootstrap: bool,
    label: std::borrow::Cow<'static, str>,
}

impl PartialEq for TargetStrategy
{
    fn eq(&self, other: &Self) -> bool
    {
        return self.id == other.id;
    }
}

impl Eq for TargetStrategy {}

impl PartialOrd for TargetStrategy
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering>
    {
        return Some(self.cmp(other));
    }
}

impl Ord for TargetStrategy
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering
    {
        return self.id.cmp(&other.id);
    }
}

impl std::hash::Hash for TargetStrategy
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H)
    {
        self.id.hash(state);
    }
}

impl TargetStrategy
{
    const fn mechanism(
        id: &'static str,
        destination: Option<&'static str>,
        bootstrap: bool,
        label: &'static str,
    ) -> Self
    {
        return Self {
            id: std::borrow::Cow::Borrowed(id),
            destination: match destination
            {
                Some(value) => Some(std::borrow::Cow::Borrowed(value)),
                None => None,
            },
            bootstrap,
            label: std::borrow::Cow::Borrowed(label),
        };
    }

    /// A content route selected by a package's component rule. `destination`
    /// is the placement destination key the route resolves through.
    pub fn component(
        destination: DestinationId,
        label: impl Into<std::borrow::Cow<'static, str>>,
    ) -> Self
    {
        let destination = destination.as_str().to_string();
        return Self {
            id: std::borrow::Cow::Owned(destination.clone()),
            destination: Some(std::borrow::Cow::Owned(destination)),
            bootstrap: false,
            label: label.into(),
        };
    }

    /// The same open strategy id with a report-specific label.
    pub fn with_label(&self, label: impl Into<std::borrow::Cow<'static, str>>) -> Self
    {
        return Self {
            id: self.id.clone(),
            destination: self.destination.clone(),
            bootstrap: self.bootstrap,
            label: label.into(),
        };
    }

    pub fn label(&self) -> &str
    {
        return self.label.as_ref();
    }

    pub fn id(&self) -> &str
    {
        return self.id.as_ref();
    }

    /// The placement destination key this strategy resolves through, when it
    /// is a destination route rather than an engine-only mechanism.
    pub fn destination_id(&self) -> Option<DestinationId>
    {
        return DestinationId::parse(self.destination.as_deref()?).ok();
    }

    pub fn is_bootstrap(&self) -> bool
    {
        return self.bootstrap;
    }

    // engine-member: allow: engine-wide placement mechanism
    pub const GAME_ROOT: Self = Self::mechanism("game-root", None, true, "game root");
    // engine-member: allow: engine-wide placement mechanism
    pub const PACKAGE_COMPONENT: Self =
        Self::mechanism("package-component", None, false, "package component");
    // engine-member: allow: engine-wide placement mechanism
    pub const LOADER_ROOT: Self =
        Self::mechanism("loader-root", None, true, "loader root");
    // engine-member: allow: engine-wide placement mechanism
    pub const MODS_FOLDER: Self =
        Self::mechanism("mods-folder", Some("direct-managed"), false, "mods folder");
    // engine-member: allow: engine-wide placement mechanism
    pub const ARCHIVE_FILE: Self =
        Self::mechanism("archive-file", Some("direct-managed"), false, "archive file");
    // engine-member: allow: engine-wide placement mechanism
    pub const LOOSE_CONTENT: Self =
        Self::mechanism("loose-content", Some("direct-managed"), false, "loose content");
    // engine-member: allow: engine-wide placement mechanism
    pub const LOOSE_OVERLAY: Self =
        Self::mechanism("loose-overlay", Some("direct-managed"), false, "loose overlay");
    // engine-member: allow: engine-wide placement mechanism
    pub const ENGINE_ROOT: Self =
        Self::mechanism("engine-root", Some("direct-managed"), false, "engine root");
    // engine-member: allow: engine-wide placement mechanism
    pub const ENGINE_FOLDER: Self =
        Self::mechanism("engine-folder", Some("direct-managed"), false, "engine folder");
    // engine-member: allow: engine-wide placement mechanism
    pub const README_PLACEMENT: Self = Self::mechanism(
        "readme-placement",
        Some("direct-managed"),
        false,
        "game directory (readme placement)",
    );
    // engine-member: allow: engine-wide placement mechanism
    pub const README_VETO: Self = Self::mechanism(
        "readme-veto",
        Some("direct-managed"),
        false,
        "game directory (loader layout vetoed)",
    );
    // engine-member: allow: engine-wide placement mechanism
    pub const MIRROR_ROOT: Self =
        Self::mechanism("mirror-root", Some("direct-managed"), false, ".");
    // engine-member: allow: engine-wide placement mechanism
    pub const SAME_AS_PLUGIN: Self =
        Self::mechanism("same-as-plugin", Some("direct-managed"), false, "same target as plugin");
    // engine-member: allow: engine-wide placement mechanism
    pub const OTHER: Self = Self::mechanism("other", Some("direct-managed"), false, "");
}
