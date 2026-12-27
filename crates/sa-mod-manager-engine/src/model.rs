mod config;
mod display;
mod install;
mod mode;
mod package;
mod profile;
mod rules;
mod save;
mod selection;
mod update;

pub use sa_mod_manager_foundation::app_error::{AppError, AppErrorKind, ErrorContext};
pub use display::{
    DisplayThumbnail, EffectiveDisplay, ModDisplayRecord, humanize_mod_name, repair_mojibake,
    summarize_text,
};
pub use config::{
    ModConfigJson, ModInstallRootJson, ReadmeConflictEntry, ReadmeOrderEntry,
};
pub use install::TargetKind;
pub(crate) use install::{
    CompletedPlanParts, CopyJournalContext, InstallApplyState, InstallOperation, InstallPlan,
    PlanBuildCollections, PlanBuildContext, PlanPlacement, RunApplyState, RunInstallContext,
};
pub use mode::{Activation, DryRun, ForceMode, HashDepth};
pub(crate) use mode::RootShape;
pub use package::{
    ArchiveEntryFields, DeclaredDependency, EntryClassificationState, ManifestInstallRoot,
    ManualPayload, PackageMetadata,
    NestedArchiveInfo, PackageKind, PackageRef, PackageReport, PackageSummary,
    ReadmeAction, ReadmeDocument, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
    external_container, multi_volume_part, MultiVolumePart,
};
pub use profile::{CommandOptions, ProfileModActivation};
pub use profile::{
    ProfileDisplay, ProfileJson, ProfileModEntry, ProfileOrderRule, ProfileRootOverride, profile_display,
    profile_label,
};
pub(crate) use rules::{
    CandidateDetection, CandidateMetadata, CandidateRootKey, InstallCandidate,
    };
pub use save::{ResolvedSavePolicy, SaveBackupMode, SaveRootLookup};
pub(crate) use save::{SavePolicy, SaveRules};
pub use selection::{GameCompatMode, GameCompatOrigin, ReviewState, UpdatePolicyMode, UpdateSourceKind};
pub use selection::{
    CowEntryKind, DeployEventKind, ReadmeOrderKind, CowBuildPhase, DeclaredDependencyKind, MetadataFormat,
    VersionScheme,
};
pub use update::{
    GameVersionRange, ModGameCompatibility, ModUpdatePolicy, ModUpdateSource,
};
pub use sa_mod_manager_packages::model::{GameId, PackageShape};
pub use sa_mod_manager_packages::model::{
    AdoptStyle, CapabilityId, CodecId, CompanionFiles, CompatRuleFixKind, CompatRuleKind, Component,
    ComponentId, ComponentRule, ContentCategory, ContentCategoryRule, ContentViewer, ContextRule,
    DEFAULT_VIEWER_ID, DestinationId, HazardRuleKind, PackageEntry, PackageId, PackageShapeRule,
    PackageShapeRuleKind, RuntimeCapability, RuntimeKind, SaveSpec, Severity, StrategyConcern, StrategyId,
    TargetStrategy, VariantId, ViewerBadge, ViewerColumn, ViewerColumnKind, ViewerGrouping, ViewerSection,
    classify_package_shape, classify_package_shape_with, validate_identifier, validate_viewer_id,
};
