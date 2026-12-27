use crate::prelude::*;

/// A rule that classifies a package path into a [`Component`]. Owned string_list so
/// rules can come from the built-in set *or* a user config file at runtime.
#[derive(Clone)]
pub struct ComponentRule
{
    pub component: Component,
    pub contains: Vec<String>,
    pub prefixes: Vec<String>,
    pub suffixes: Vec<String>,
    /// Placement strategy id and report label a package selected for this
    /// component; `None` means the rule only classifies, it does not route.
    pub strategy: Option<TargetStrategy>,
    /// Whether the generic detector creates a candidate for this rule.
    pub route: bool,
    /// Whether a matched path's source root is its top-level folder rather
    /// than the file's parent folder.
    pub top_root: bool,
    /// Whether routed detection accepts `contains` only in the first segment.
    pub root_only: bool,
    /// Engine-neutral semantic role the package assigned to this component.
    pub role: Option<String>,
    /// Optional package-authored report note for the detected candidate.
    pub note: Option<String>,
}
