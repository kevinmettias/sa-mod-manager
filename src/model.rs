mod app_error;
mod config;
mod display;
mod identifiers;
mod install;
mod mode;
mod package;
mod profile;
mod rules;
mod save;
mod selection;
mod update;

pub(crate) use app_error::{AppError, AppErrorKind, ErrorContext};
pub(crate) use display::{
    DisplayThumbnail, EffectiveDisplay, ModDisplayRecord, humanize_mod_name, repair_mojibake,
    summarize_text,
};
pub(crate) use identifiers::{CapabilityId, CodecId, ComponentId, DestinationId, GameId, PackageId, VariantId};
pub(crate) use config::{
    ModConfigJson, ModInstallRootJson, ReadmeConflictEntry, ReadmeOrderEntry,
};
pub(crate) use install::{
    CompletedPlanParts, CopyJournalContext, InstallApplyState, InstallOperation, InstallPlan,
    PlanBuildCollections, PlanBuildContext, PlanPlacement, RunApplyState, RunInstallContext, TargetKind,
};
pub(crate) use mode::{Activation, DryRun, ForceMode, HashDepth, RootShape};
pub(crate) use package::{
    ArchiveEntryFields, DeclaredDependency, EntryClassificationState, ManifestInstallRoot,
    ManualPayload, PackageMetadata,
    NestedArchiveInfo, PackageEntry, PackageKind, PackageRef, PackageReport, PackageShape, PackageSummary,
    ReadmeAction, ReadmeDocument, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
    classify_package_shape, external_container, multi_volume_part, MultiVolumePart,
};
pub(crate) use profile::{
    CommandOptions, ProfileDisplay, ProfileJson, ProfileModActivation, ProfileModEntry,
    ProfileOrderRule, ProfileRootOverride, profile_display, profile_label,
};
pub(crate) use rules::{
    CandidateDetection, CandidateMetadata, CandidateRootKey, Component, ComponentRule, ContextRule, InstallCandidate,
    TargetStrategy,
};
pub(crate) use save::{ResolvedSavePolicy, SaveBackupMode, SavePolicy, SaveRules, SaveSpec};
pub(crate) use selection::{
    AdoptStyle, CompatRuleFixKind, CompatRuleKind, CowEntryKind, DeployEventKind, DoctorProfile,
    GameCompatMode, GameCompatOrigin, HazardRuleKind, ReadmeOrderKind, ReviewState, RuntimeKind,
    DeclaredDependencyKind, MetadataFormat, Severity, UpdatePolicyMode, UpdateSourceKind,
    VersionScheme,
};
pub(crate) use update::{
    GameVersionRange, ModGameCompatibility, ModUpdatePolicy, ModUpdateSource,
};
