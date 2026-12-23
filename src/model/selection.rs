//! Typed host selections a package policy names: which doctor runs for a game,
//! how adoption reads the live folder, and what a runtime entry represents.

use crate::prelude::*;
use std::borrow::Cow;
use std::fmt;

/// How serious a finding a package policy or compatibility rule declares is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: Severity
pub(crate) enum Severity
{
    Info,
    Warning,
    Error,
}

impl Severity
{
    pub(crate) const ALL: [Severity; 3] = [Severity::Info, Severity::Warning, Severity::Error];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|severity| severity.id() == id);
    }

    pub(crate) fn label(self) -> &'static str
    {
        return self.id();
    }
}

impl fmt::Display for Severity
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// The doctor profile id a package's `game.toml` names. This is an open,
/// validated identifier: compiled or plugin doctor implementations resolve it
/// outside the core host.
/// open-identity: DoctorProfile
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct DoctorProfile(Cow<'static, str>);

impl DoctorProfile
{
    pub(crate) fn parse(value: &str) -> Result<Self, String>
    {
        let trimmed = value.trim();
        super::identifiers::validate_identifier("doctor profile id", trimmed)?;
        return Ok(Self(Cow::Owned(trimmed.to_string())));
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::parse(id).ok();
    }

    pub(crate) fn as_str(&self) -> &str
    {
        return self.0.as_ref();
    }

    pub(crate) fn id(&self) -> &str
    {
        return self.0.as_ref();
    }

    pub(crate) fn key(&self) -> String
    {
        return self.0.to_string();
    }
}

impl fmt::Display for DoctorProfile
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.0.as_ref());
    }
}

/// How a package's `adopt.toml` reads the live game folder in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: AdoptStyle
pub(crate) enum AdoptStyle
{
    Loose,
    Modloader,
    ModsTree,
}

impl AdoptStyle
{
    pub(crate) const ALL: [AdoptStyle; 3] =
        [AdoptStyle::Loose, AdoptStyle::Modloader, AdoptStyle::ModsTree];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            AdoptStyle::Loose => "loose",
            AdoptStyle::Modloader => "modloader", // domain-vocabulary: allow: host mechanism id selected by package data
            AdoptStyle::ModsTree => "mods-tree",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|style| style.id() == id);
    }
}

/// What one runtime entry in `infrastructure.toml` represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: RuntimeKind
pub(crate) enum RuntimeKind
{
    Modloader,
    Cleo,
}

impl RuntimeKind
{
    pub(crate) const ALL: [RuntimeKind; 2] = [RuntimeKind::Modloader, RuntimeKind::Cleo];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            RuntimeKind::Modloader => "modloader", // domain-vocabulary: allow: host mechanism id selected by package data
            RuntimeKind::Cleo => "cleo", // domain-vocabulary: allow: host mechanism id selected by package data
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// Which content hazard a package's `hazards.toml` rule evaluates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: HazardRuleKind
pub(crate) enum HazardRuleKind
{
    ProvidersFile,
    ReplacedFile,
    ReplacedSuffix,
    MissingLoader,
    DuplicateLoaders,
    LayeredOverlay,
    FolderRequiresPatch,
}

impl HazardRuleKind
{
    pub(crate) const ALL: [HazardRuleKind; 7] = [
        HazardRuleKind::ProvidersFile,
        HazardRuleKind::ReplacedFile,
        HazardRuleKind::ReplacedSuffix,
        HazardRuleKind::MissingLoader,
        HazardRuleKind::DuplicateLoaders,
        HazardRuleKind::LayeredOverlay,
        HazardRuleKind::FolderRequiresPatch,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            HazardRuleKind::ProvidersFile => "providers-file",
            HazardRuleKind::ReplacedFile => "replaced-file",
            HazardRuleKind::ReplacedSuffix => "replaced-suffix",
            HazardRuleKind::MissingLoader => "missing-loader",
            HazardRuleKind::DuplicateLoaders => "duplicate-loaders",
            HazardRuleKind::LayeredOverlay => "layered-overlay",
            HazardRuleKind::FolderRequiresPatch => "folder-requires-patch",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// What a compatibility catalog rule in `compatibility-rules.json` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CompatRuleKind
pub(crate) enum CompatRuleKind
{
    Conflict,
    Warning,
    IgnoreFile,
    Requires,
    PriorityAbove,
}

impl CompatRuleKind
{
    pub(crate) const ALL: [CompatRuleKind; 5] = [
        CompatRuleKind::Conflict,
        CompatRuleKind::Warning,
        CompatRuleKind::IgnoreFile,
        CompatRuleKind::Requires,
        CompatRuleKind::PriorityAbove,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            CompatRuleKind::Conflict => "conflict",
            CompatRuleKind::Warning => "warning",
            CompatRuleKind::IgnoreFile => "ignore_file",
            CompatRuleKind::Requires => "requires",
            CompatRuleKind::PriorityAbove => "priority_above",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// What a compatibility rule's fix applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CompatRuleFixKind
pub(crate) enum CompatRuleFixKind
{
    IgnoreFile,
    PriorityAbove,
}

impl CompatRuleFixKind
{
    pub(crate) const ALL: [CompatRuleFixKind; 2] =
        [CompatRuleFixKind::IgnoreFile, CompatRuleFixKind::PriorityAbove];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            CompatRuleFixKind::IgnoreFile => "ignore_file",
            CompatRuleFixKind::PriorityAbove => "priority_above",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// How one file entered a copy-on-write environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CowEntryKind
pub(crate) enum CowEntryKind
{
    Link,
    Clone,
    Copy,
    Overlay,
    Skip,
    Missing,
}

impl CowEntryKind
{
    pub(crate) const ALL: [CowEntryKind; 6] = [
        CowEntryKind::Link,
        CowEntryKind::Clone,
        CowEntryKind::Copy,
        CowEntryKind::Overlay,
        CowEntryKind::Skip,
        CowEntryKind::Missing,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            CowEntryKind::Link => "link",
            CowEntryKind::Clone => "clone",
            CowEntryKind::Copy => "copy",
            CowEntryKind::Overlay => "overlay",
            CowEntryKind::Skip => "skip",
            CowEntryKind::Missing => "missing",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

impl fmt::Display for CowEntryKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// One recorded deploy-history transition of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: DeployEventKind
pub(crate) enum DeployEventKind
{
    #[serde(rename = "prepared")]
    Prepared,
    #[serde(rename = "rolled-back")]
    RolledBack,
}

impl DeployEventKind
{
    pub(crate) const ALL: [DeployEventKind; 2] =
        [DeployEventKind::Prepared, DeployEventKind::RolledBack];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            DeployEventKind::Prepared => "prepared",
            DeployEventKind::RolledBack => "rolled-back",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

impl fmt::Display for DeployEventKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Where a mod's release information comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: UpdateSourceKind
pub(crate) enum UpdateSourceKind
{
    Manual,
    Nexus,
    Github,
    Page,
}

impl Default for UpdateSourceKind
{
    fn default() -> Self
    {
        return UpdateSourceKind::Manual;
    }
}

impl UpdateSourceKind
{
    pub(crate) const ALL: [UpdateSourceKind; 4] = [
        UpdateSourceKind::Manual,
        UpdateSourceKind::Nexus,
        UpdateSourceKind::Github,
        UpdateSourceKind::Page,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            UpdateSourceKind::Manual => "manual",
            UpdateSourceKind::Nexus => "nexus",
            UpdateSourceKind::Github => "github",
            UpdateSourceKind::Page => "page",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

impl fmt::Display for UpdateSourceKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// What the manager may do when a newer release exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: UpdatePolicyMode
pub(crate) enum UpdatePolicyMode
{
    Auto,
    Notify,
    #[serde(alias = "ignored")]
    Pinned,
    Manual,
}

impl Default for UpdatePolicyMode
{
    fn default() -> Self
    {
        return UpdatePolicyMode::Auto;
    }
}

impl UpdatePolicyMode
{
    pub(crate) const ALL: [UpdatePolicyMode; 4] = [
        UpdatePolicyMode::Auto,
        UpdatePolicyMode::Notify,
        UpdatePolicyMode::Pinned,
        UpdatePolicyMode::Manual,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            UpdatePolicyMode::Auto => "auto",
            UpdatePolicyMode::Notify => "notify",
            UpdatePolicyMode::Pinned => "pinned",
            UpdatePolicyMode::Manual => "manual",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|mode| mode.id() == id);
    }
}

impl fmt::Display for UpdatePolicyMode
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Which direction a readme load-order statement places this mod in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ReadmeOrderKind
pub(crate) enum ReadmeOrderKind
{
    After,
    Before,
}

impl ReadmeOrderKind
{
    pub(crate) const ALL: [ReadmeOrderKind; 2] = [ReadmeOrderKind::After, ReadmeOrderKind::Before];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            ReadmeOrderKind::After => "after",
            ReadmeOrderKind::Before => "before",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

impl fmt::Display for ReadmeOrderKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Whether a declared game-version incompatibility warns or blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: GameCompatMode
pub(crate) enum GameCompatMode
{
    #[default]
    Warn,
    Block,
}

impl GameCompatMode
{
    pub(crate) const ALL: [GameCompatMode; 2] = [GameCompatMode::Warn, GameCompatMode::Block];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            GameCompatMode::Warn => "warn",
            GameCompatMode::Block => "block",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|mode| mode.id() == id);
    }
}

impl fmt::Display for GameCompatMode
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Who declared a mod's game-version compatibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: GameCompatOrigin
pub(crate) enum GameCompatOrigin
{
    Readme,
    Metadata,
    #[default]
    Manual,
}

impl GameCompatOrigin
{
    pub(crate) const ALL: [GameCompatOrigin; 3] =
        [GameCompatOrigin::Readme, GameCompatOrigin::Metadata, GameCompatOrigin::Manual];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            GameCompatOrigin::Readme => "readme",
            GameCompatOrigin::Metadata => "metadata",
            GameCompatOrigin::Manual => "manual",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|origin| origin.id() == id);
    }
}

impl fmt::Display for GameCompatOrigin
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Where an imported mod sits in the review gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ReviewState
pub(crate) enum ReviewState
{
    Approved,
    NeedsReview,
    Auto,
}

impl ReviewState
{
    pub(crate) const ALL: [ReviewState; 3] =
        [ReviewState::Approved, ReviewState::NeedsReview, ReviewState::Auto];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            ReviewState::Approved => "approved",
            ReviewState::NeedsReview => "needs-review",
            ReviewState::Auto => "auto",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|state| state.id() == id);
    }
}

impl fmt::Display for ReviewState
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// How a release version is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: VersionScheme
pub(crate) enum VersionScheme
{
    Numeric,
    Semver,
    Calver,
    BuildId,
    Manual,
    Unknown,
}

impl VersionScheme
{
    pub(crate) const ALL: [VersionScheme; 6] = [
        VersionScheme::Numeric,
        VersionScheme::Semver,
        VersionScheme::Calver,
        VersionScheme::BuildId,
        VersionScheme::Manual,
        VersionScheme::Unknown,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            VersionScheme::Numeric => "numeric",
            VersionScheme::Semver => "semver",
            VersionScheme::Calver => "calver",
            VersionScheme::BuildId => "build-id",
            VersionScheme::Manual => "manual",
            VersionScheme::Unknown => "unknown",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|scheme| scheme.id() == id);
    }
}

impl fmt::Display for VersionScheme
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// What a package's own metadata declares about one dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: DeclaredDependencyKind
pub(crate) enum DeclaredDependencyKind
{
    Requires,
    Conflicts,
    Suggests,
    Discourages,
    Before,
    After,
}

impl DeclaredDependencyKind
{
    pub(crate) const ALL: [DeclaredDependencyKind; 6] = [
        DeclaredDependencyKind::Requires,
        DeclaredDependencyKind::Conflicts,
        DeclaredDependencyKind::Suggests,
        DeclaredDependencyKind::Discourages,
        DeclaredDependencyKind::Before,
        DeclaredDependencyKind::After,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            DeclaredDependencyKind::Requires => "requires",
            DeclaredDependencyKind::Conflicts => "conflicts",
            DeclaredDependencyKind::Suggests => "suggests",
            DeclaredDependencyKind::Discourages => "discourages",
            DeclaredDependencyKind::Before => "before",
            DeclaredDependencyKind::After => "after",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

impl fmt::Display for DeclaredDependencyKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Which well-known metadata format a package's own document uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: MetadataFormat
pub(crate) enum MetadataFormat
{
    #[serde(rename = "fabric")]
    Fabric,
    #[serde(rename = "forge")]
    Forge,
    #[serde(rename = "neoforge")]
    NeoForge,
    #[serde(rename = "bethesda")]
    Bethesda,
    #[serde(rename = "fluffy-modinfo")]
    FluffyModinfo,
    #[serde(rename = "minecraft-pack")]
    MinecraftPack,
}

impl MetadataFormat
{
    pub(crate) const ALL: [MetadataFormat; 6] = [
        MetadataFormat::Fabric,
        MetadataFormat::Forge,
        MetadataFormat::NeoForge,
        MetadataFormat::Bethesda,
        MetadataFormat::FluffyModinfo,
        MetadataFormat::MinecraftPack,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            MetadataFormat::Fabric => "fabric",
            MetadataFormat::Forge => "forge",
            MetadataFormat::NeoForge => "neoforge",
            MetadataFormat::Bethesda => "bethesda",
            MetadataFormat::FluffyModinfo => "fluffy-modinfo",
            MetadataFormat::MinecraftPack => "minecraft-pack",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|format| format.id() == id);
    }
}

impl fmt::Display for MetadataFormat
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

macro_rules! display_via_id
{
    ($($ty:ty),* $(,)?) =>
    {
        $(
            impl fmt::Display for $ty
            {
                fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
                {
                    return formatter.write_str(self.id());
                }
            }
        )*
    };
}

display_via_id!(
    AdoptStyle,
    RuntimeKind,
    HazardRuleKind,
    CompatRuleKind,
    CompatRuleFixKind,
);

#[cfg(test)]
mod tests;

/// One stage of a copy-on-write environment build reported to progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CowBuildPhase
pub(crate) enum CowBuildPhase
{
    #[default]
    Base,
    Overlay,
    Finalizing,
}

impl CowBuildPhase
{
    pub(crate) const ALL: [CowBuildPhase; 3] = [
        CowBuildPhase::Base,
        CowBuildPhase::Overlay,
        CowBuildPhase::Finalizing,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            CowBuildPhase::Base => "base",
            CowBuildPhase::Overlay => "overlay",
            CowBuildPhase::Finalizing => "finalizing",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|phase| phase.id() == id);
    }
}

impl fmt::Display for CowBuildPhase
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// Which policy axis a package-contributed strategy extends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: StrategyConcern
// strategy-concern: StrategyConcern
pub(crate) enum StrategyConcern
{
    Deployment,
    Launch,
    Conflicts,
    LoadOrder,
    Placement,
    Saves,
    Bootstrap,
}

impl StrategyConcern
{
    pub(crate) const ALL: [StrategyConcern; 7] = [
        StrategyConcern::Deployment,
        StrategyConcern::Launch,
        StrategyConcern::Conflicts,
        StrategyConcern::LoadOrder,
        StrategyConcern::Placement,
        StrategyConcern::Saves,
        StrategyConcern::Bootstrap,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            StrategyConcern::Deployment => "deployment",
            StrategyConcern::Launch => "launch",
            StrategyConcern::Conflicts => "conflicts",
            StrategyConcern::LoadOrder => "load-order",
            StrategyConcern::Placement => "placement",
            StrategyConcern::Saves => "saves",
            StrategyConcern::Bootstrap => "bootstrap",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|concern| concern.id() == id);
    }

    /// The plugin operation a contributed strategy for this concern must
    /// declare and the host invokes.
    pub(crate) fn operation(self) -> &'static str
    {
        return match self
        {
            StrategyConcern::Deployment => "resolve_deployment",
            StrategyConcern::Launch => "resolve_launch",
            StrategyConcern::Conflicts => "resolve_conflicts",
            StrategyConcern::LoadOrder => "resolve_load_order",
            StrategyConcern::Placement => "resolve_placement",
            StrategyConcern::Saves => "resolve_saves",
            StrategyConcern::Bootstrap => "resolve_bootstrap",
        };
    }
}

impl fmt::Display for StrategyConcern
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// How a content category's entries are presented by the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ContentViewerKind
pub(crate) enum ContentViewerKind
{
    LoaderFolders,
    ScriptCompanions,
    PluginLoaders,
    Grouped,
}

impl ContentViewerKind
{
    pub(crate) const ALL: [ContentViewerKind; 4] = [
        ContentViewerKind::LoaderFolders,
        ContentViewerKind::ScriptCompanions,
        ContentViewerKind::PluginLoaders,
        ContentViewerKind::Grouped,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            ContentViewerKind::LoaderFolders => "loader-folders",
            ContentViewerKind::ScriptCompanions => "script-companions",
            ContentViewerKind::PluginLoaders => "plugin-loaders",
            ContentViewerKind::Grouped => "grouped",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|viewer| viewer.id() == id);
    }
}

impl fmt::Display for ContentViewerKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// How a package shape rule classifies a package's entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: PackageShapeRuleKind
pub(crate) enum PackageShapeRuleKind
{
    InstallerWithoutContent,
    TopFolderRole,
    RootRole,
    AnyExtension,
    TopFolderAny,
    SingleTopFolder,
    Fallback,
}

impl PackageShapeRuleKind
{
    pub(crate) const ALL: [PackageShapeRuleKind; 7] = [
        PackageShapeRuleKind::InstallerWithoutContent,
        PackageShapeRuleKind::TopFolderRole,
        PackageShapeRuleKind::RootRole,
        PackageShapeRuleKind::AnyExtension,
        PackageShapeRuleKind::TopFolderAny,
        PackageShapeRuleKind::SingleTopFolder,
        PackageShapeRuleKind::Fallback,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            PackageShapeRuleKind::InstallerWithoutContent => "installer-without-content",
            PackageShapeRuleKind::TopFolderRole => "top-folder-role",
            PackageShapeRuleKind::RootRole => "root-role",
            PackageShapeRuleKind::AnyExtension => "any-extension",
            PackageShapeRuleKind::TopFolderAny => "top-folder-any",
            PackageShapeRuleKind::SingleTopFolder => "single-top-folder",
            PackageShapeRuleKind::Fallback => "fallback",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|rule| rule.id() == id);
    }
}

impl fmt::Display for PackageShapeRuleKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}
