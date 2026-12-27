//! The closed choices a package file spells: each has an id and refuses any other spelling.

use crate::prelude::*;
use std::borrow::Cow;

/// How serious a finding a package policy or compatibility rule declares is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: Severity
pub enum Severity
{
    Info,
    Warning,
    Error,
}

impl Severity
{
    pub const ALL: [Severity; 3] = [Severity::Info, Severity::Warning, Severity::Error];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|severity| severity.id() == id);
    }

    pub fn label(self) -> &'static str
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

/// How a package's `adopt.toml` reads the live game folder in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: AdoptStyle
pub enum AdoptStyle
{
    Loose,
    Modloader,
    ModsTree,
}

impl AdoptStyle
{
    pub const ALL: [AdoptStyle; 3] =
        [AdoptStyle::Loose, AdoptStyle::Modloader, AdoptStyle::ModsTree];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            AdoptStyle::Loose => "loose",
            AdoptStyle::Modloader => "modloader", // domain-vocabulary: allow: host mechanism id selected by package data
            AdoptStyle::ModsTree => "mods-tree",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|style| style.id() == id);
    }
}

/// Which runtime one entry in `infrastructure.toml` represents. A package
/// names its own: the host checks presence, reports mods that need the runtime
/// and lists it for any kind. What the host does beyond that is selected by
/// the entry's [`RuntimeCapability`] list, never by this id.
/// open-identity: RuntimeKind
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct RuntimeKind(Cow<'static, str>);

impl RuntimeKind
{
    pub fn parse(value: &str) -> Result<Self, String>
    {
        let trimmed = value.trim();
        super::identifiers::validate_identifier("runtime kind", trimmed)?;
        return Ok(Self(Cow::Owned(trimmed.to_string())));
    }

    pub fn id(&self) -> &str
    {
        return self.0.as_ref();
    }
}

/// A host mechanism a runtime entry asks for beyond presence checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: RuntimeCapability
pub enum RuntimeCapability
{
    /// The runtime loads each mod from its own subfolder of the runtime
    /// folder, in the order of the priorities its config file holds.
    FolderPriorities,
    /// The runtime loads scripts and plugin modules from its folder, which a
    /// package plugin inventories and checks.
    ScriptInventory,
}

impl RuntimeCapability
{
    pub const ALL: [RuntimeCapability; 2] = [
        RuntimeCapability::FolderPriorities,
        RuntimeCapability::ScriptInventory,
    ];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            RuntimeCapability::FolderPriorities => "folder-priorities",
            RuntimeCapability::ScriptInventory => "script-inventory",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|capability| capability.id() == id);
    }
}

/// Which content hazard a package's `hazards.toml` rule evaluates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: HazardRuleKind
pub enum HazardRuleKind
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
    pub const ALL: [HazardRuleKind; 7] = [
        HazardRuleKind::ProvidersFile,
        HazardRuleKind::ReplacedFile,
        HazardRuleKind::ReplacedSuffix,
        HazardRuleKind::MissingLoader,
        HazardRuleKind::DuplicateLoaders,
        HazardRuleKind::LayeredOverlay,
        HazardRuleKind::FolderRequiresPatch,
    ];

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// What a compatibility catalog rule in `compatibility-rules.json` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CompatRuleKind
pub enum CompatRuleKind
{
    Conflict,
    Warning,
    IgnoreFile,
    Requires,
    PriorityAbove,
}

impl CompatRuleKind
{
    pub const ALL: [CompatRuleKind; 5] = [
        CompatRuleKind::Conflict,
        CompatRuleKind::Warning,
        CompatRuleKind::IgnoreFile,
        CompatRuleKind::Requires,
        CompatRuleKind::PriorityAbove,
    ];

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// What a compatibility rule's fix applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: CompatRuleFixKind
pub enum CompatRuleFixKind
{
    IgnoreFile,
    PriorityAbove,
}

impl CompatRuleFixKind
{
    pub const ALL: [CompatRuleFixKind; 2] =
        [CompatRuleFixKind::IgnoreFile, CompatRuleFixKind::PriorityAbove];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            CompatRuleFixKind::IgnoreFile => "ignore_file",
            CompatRuleFixKind::PriorityAbove => "priority_above",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// Which policy axis a package-contributed strategy extends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: StrategyConcern
// strategy-concern: StrategyConcern
pub enum StrategyConcern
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
    pub const ALL: [StrategyConcern; 7] = [
        StrategyConcern::Deployment,
        StrategyConcern::Launch,
        StrategyConcern::Conflicts,
        StrategyConcern::LoadOrder,
        StrategyConcern::Placement,
        StrategyConcern::Saves,
        StrategyConcern::Bootstrap,
    ];

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|concern| concern.id() == id);
    }

    /// The plugin operation a contributed strategy for this concern must
    /// declare and the host invokes.
    pub fn operation(self) -> &'static str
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

/// How a package shape rule classifies a package's entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: PackageShapeRuleKind
pub enum PackageShapeRuleKind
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
    pub const ALL: [PackageShapeRuleKind; 7] = [
        PackageShapeRuleKind::InstallerWithoutContent,
        PackageShapeRuleKind::TopFolderRole,
        PackageShapeRuleKind::RootRole,
        PackageShapeRuleKind::AnyExtension,
        PackageShapeRuleKind::TopFolderAny,
        PackageShapeRuleKind::SingleTopFolder,
        PackageShapeRuleKind::Fallback,
    ];

    pub fn id(self) -> &'static str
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

    pub fn from_id(id: &str) -> Option<Self>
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
    RuntimeCapability,
    RuntimeKind,
    HazardRuleKind,
    CompatRuleKind,
    CompatRuleFixKind,
);
