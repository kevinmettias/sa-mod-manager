//! Typed host selections a package policy names: which doctor runs for a game,
//! how adoption reads the live folder, and what a runtime entry represents.

use crate::prelude::*;
use std::fmt;

/// How one file entered a copy-on-write environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CowEntryKind
pub enum CowEntryKind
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

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum DeployEventKind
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

    pub fn id(self) -> &'static str
    {
        return match self
        {
            DeployEventKind::Prepared => "prepared",
            DeployEventKind::RolledBack => "rolled-back",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum UpdateSourceKind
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

    pub fn id(self) -> &'static str
    {
        return match self
        {
            UpdateSourceKind::Manual => "manual",
            UpdateSourceKind::Nexus => "nexus",
            UpdateSourceKind::Github => "github",
            UpdateSourceKind::Page => "page",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum UpdatePolicyMode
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

    pub fn id(self) -> &'static str
    {
        return match self
        {
            UpdatePolicyMode::Auto => "auto",
            UpdatePolicyMode::Notify => "notify",
            UpdatePolicyMode::Pinned => "pinned",
            UpdatePolicyMode::Manual => "manual",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum ReadmeOrderKind
{
    After,
    Before,
}

impl ReadmeOrderKind
{
    pub(crate) const ALL: [ReadmeOrderKind; 2] = [ReadmeOrderKind::After, ReadmeOrderKind::Before];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            ReadmeOrderKind::After => "after",
            ReadmeOrderKind::Before => "before",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum GameCompatMode
{
    #[default]
    Warn,
    Block,
}

impl GameCompatMode
{
    pub(crate) const ALL: [GameCompatMode; 2] = [GameCompatMode::Warn, GameCompatMode::Block];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            GameCompatMode::Warn => "warn",
            GameCompatMode::Block => "block",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum GameCompatOrigin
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

    pub fn id(self) -> &'static str
    {
        return match self
        {
            GameCompatOrigin::Readme => "readme",
            GameCompatOrigin::Metadata => "metadata",
            GameCompatOrigin::Manual => "manual",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum ReviewState
{
    Approved,
    NeedsReview,
    Auto,
}

impl ReviewState
{
    pub(crate) const ALL: [ReviewState; 3] =
        [ReviewState::Approved, ReviewState::NeedsReview, ReviewState::Auto];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            ReviewState::Approved => "approved",
            ReviewState::NeedsReview => "needs-review",
            ReviewState::Auto => "auto",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum VersionScheme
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

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum DeclaredDependencyKind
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

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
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
pub enum MetadataFormat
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

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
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





#[cfg(test)]
mod tests;

/// One stage of a copy-on-write environment build reported to progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CowBuildPhase
pub enum CowBuildPhase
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

    pub fn id(self) -> &'static str
    {
        return match self
        {
            CowBuildPhase::Base => "base",
            CowBuildPhase::Overlay => "overlay",
            CowBuildPhase::Finalizing => "finalizing",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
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


