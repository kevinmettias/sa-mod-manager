use crate::prelude::*;

/// A rule that classifies a package path into a [`Component`]. Owned string_list so
/// rules can come from the built-in set *or* a user config file at runtime.
pub(crate) struct ComponentRule
{
    pub(crate) component: Component,
    pub(crate) contains: Vec<String>,
    pub(crate) prefixes: Vec<String>,
    pub(crate) suffixes: Vec<String>,
    /// Placement strategy id and report label a package selected for this
    /// component; `None` means the rule only classifies, it does not route.
    pub(crate) strategy: Option<TargetStrategy>,
    /// Whether the generic detector creates a candidate for this rule.
    pub(crate) route: bool,
    /// Whether a matched path's source root is its top-level folder rather
    /// than the file's parent folder.
    pub(crate) top_root: bool,
    /// Whether routed detection accepts `contains` only in the first segment.
    pub(crate) root_only: bool,
    /// Engine-neutral semantic role the package assigned to this component.
    pub(crate) role: Option<String>,
    /// Optional package-authored report note for the detected candidate.
    pub(crate) note: Option<String>,
}
