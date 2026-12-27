//! The types package data is read into.

mod component;
mod component_rule;
mod content_category;
mod context_rule;
mod identifiers;
mod kinds;
mod package_entry;
mod package_shape;
mod save_spec;
mod target_strategy;

pub use self::component::Component;
pub use self::component_rule::ComponentRule;
pub use self::content_category::{
    CompanionFiles, ContentCategory, ContentCategoryRule, ContentViewer, DEFAULT_VIEWER_ID, ViewerBadge,
    ViewerColumn, ViewerColumnKind, ViewerGrouping, ViewerSection, validate_viewer_id,
};
pub use self::context_rule::ContextRule;
pub use self::identifiers::{
    CapabilityId, CodecId, ComponentId, DestinationId, GameId, PackageId, StrategyId, VariantId, validate_identifier,
};
pub use self::kinds::{
    AdoptStyle, CompatRuleFixKind, CompatRuleKind, HazardRuleKind, PackageShapeRuleKind, RuntimeCapability,
    RuntimeKind, Severity, StrategyConcern,
};
pub use self::package_entry::Entry as PackageEntry; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub use self::package_shape::{PackageShape, PackageShapeRule, classify_package_shape, classify_package_shape_with};
pub use self::save_spec::SaveSpec;
pub use self::target_strategy::TargetStrategy;
