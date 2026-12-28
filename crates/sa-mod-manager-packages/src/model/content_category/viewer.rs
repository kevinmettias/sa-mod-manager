//! How the Content tab shows a category's files. A package describes it as data
//! in `categories.toml`; one viewer renders every description.

use crate::model::RuntimeCapability;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The id of the viewer a category without one of its own gets.
pub const DEFAULT_VIEWER_ID: &str = "grouped";

pub fn validate_viewer_id(id: &str) -> Result<(), String>
{
    return crate::model::validate_identifier("viewer id", id);
}

/// One `[[viewer]]` description: how files are grouped, which sections and
/// columns list them, and what a group's header shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentViewer
{
    pub id: String,
    pub group_by: ViewerGrouping,
    /// The runtime mechanism whose per-folder priorities order the groups.
    pub priority_source: Option<RuntimeCapability>,
    pub badges: Vec<ViewerBadge>,
    /// In display order. None means one plain table of every file.
    pub sections: Vec<ViewerSection>,
}

impl ContentViewer
{
    /// The host's default, which describes no parts: the window shows such files
    /// in the folders of the game, or below the mods that bring them.
    pub fn grouped() -> Self
    {
        return Self {
            id: DEFAULT_VIEWER_ID.to_string(),
            group_by: ViewerGrouping::Winner,
            priority_source: None,
            badges: vec![ViewerBadge::Conflicts],
            sections: Vec::new(),
        };
    }
}

/// What the files of one collapsing group have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ViewerGrouping
pub enum ViewerGrouping
{
    /// No groups: the sections list every file.
    None,
    /// The mod whose copy of the file wins.
    Winner,
    /// The game folder the file lies in.
    Folder,
    /// The mod's own subfolder of the runtime that loads mods by priority.
    RuntimeFolder,
}

impl ViewerGrouping
{
    pub const ALL: [ViewerGrouping; 4] = [
        ViewerGrouping::None,
        ViewerGrouping::Winner,
        ViewerGrouping::Folder,
        ViewerGrouping::RuntimeFolder,
    ];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            ViewerGrouping::None => "none",
            ViewerGrouping::Winner => "winner",
            ViewerGrouping::Folder => "folder",
            ViewerGrouping::RuntimeFolder => "runtime-folder",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|grouping| return grouping.id() == id);
    }
}

impl fmt::Display for ViewerGrouping
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// What a group's header shows beside its name and file count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ViewerBadge
pub enum ViewerBadge
{
    /// How many of the group's files more than one mod writes.
    Conflicts,
    /// The group's priority, from the viewer's priority source.
    Priority,
}

impl ViewerBadge
{
    pub const ALL: [ViewerBadge; 2] = [ViewerBadge::Conflicts, ViewerBadge::Priority];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            ViewerBadge::Conflicts => "conflicts",
            ViewerBadge::Priority => "priority",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|badge| return badge.id() == id);
    }
}

impl fmt::Display for ViewerBadge
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// What one table column shows about a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// closed-catalogue: allow: fixed host selection vocabulary
// typed-selection-type: ViewerColumnKind
pub enum ViewerColumnKind
{
    Category,
    Target,
    /// The mod whose copy a run deploys, in the conflict color when several
    /// mods write the file.
    Winner,
    /// The files listed in the same row because they belong to this one.
    Companions,
    /// The mods whose copies the winner replaces.
    Overwrites,
}

impl ViewerColumnKind
{
    pub const ALL: [ViewerColumnKind; 5] = [
        ViewerColumnKind::Category,
        ViewerColumnKind::Target,
        ViewerColumnKind::Winner,
        ViewerColumnKind::Companions,
        ViewerColumnKind::Overwrites,
    ];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            ViewerColumnKind::Category => "category",
            ViewerColumnKind::Target => "target",
            ViewerColumnKind::Winner => "winner",
            ViewerColumnKind::Companions => "companions",
            ViewerColumnKind::Overwrites => "overwrites",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|column| return column.id() == id);
    }

    fn default_label(self) -> &'static str
    {
        return match self
        {
            ViewerColumnKind::Category => "Category",
            ViewerColumnKind::Target => "Target file",
            ViewerColumnKind::Winner => "Winner",
            ViewerColumnKind::Companions => "Companions",
            ViewerColumnKind::Overwrites => "Overwrites",
        };
    }

    fn default_hint(self) -> &'static str
    {
        return match self
        {
            ViewerColumnKind::Category
            | ViewerColumnKind::Target
            | ViewerColumnKind::Companions => "",
            ViewerColumnKind::Winner =>
            {
                "Load-order winner; a per-file winner override can change what a run copies"
            }
            ViewerColumnKind::Overwrites =>
            {
                "These mods' copies of this file are overwritten by the winner"
            }
        };
    }
}

impl fmt::Display for ViewerColumnKind
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.id());
    }
}

/// One column with its heading and the text shown on hover; an empty hint
/// shows none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerColumn
{
    pub kind: ViewerColumnKind,
    pub label: String,
    pub hint: String,
}

impl ViewerColumn
{
    pub fn of(kind: ViewerColumnKind) -> Self
    {
        return Self {
            kind,
            label: kind.default_label().to_string(),
            hint: kind.default_hint().to_string(),
        };
    }

    /// The columns of a table whose section names none.
    pub fn defaults() -> Vec<Self>
    {
        return vec![
            Self::of(ViewerColumnKind::Category),
            Self::of(ViewerColumnKind::Target),
            Self::of(ViewerColumnKind::Winner),
            Self::of(ViewerColumnKind::Overwrites),
        ];
    }
}

/// Which files share the row of a file with the same folder and base name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompanionFiles
{
    None,
    /// Every one that no section lists itself.
    Any,
    /// Those with one of these lowercase extensions.
    WithExtension(Vec<String>),
}

impl CompanionFiles
{
    pub fn accepts(&self, target_lower: &str) -> bool
    {
        return match self
        {
            CompanionFiles::None => false,
            CompanionFiles::Any => true,
            CompanionFiles::WithExtension(extensions) => has_extension(target_lower, extensions),
        };
    }
}

/// One titled table of a viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerSection
{
    /// Shown after the number of rows ("12 scripts").
    pub title: String,
    pub note: Option<String>,
    /// Shown in place of the table when the section has no rows.
    pub empty_text: Option<String>,
    /// Whether the section appears without rows.
    pub show_empty: bool,
    pub match_roles: Vec<String>,
    pub match_extensions: Vec<String>,
    /// Lists the proxy libraries the loaded packages name as loaders.
    pub loader_files: bool,
    pub companions: CompanionFiles,
    pub columns: Vec<ViewerColumn>,
}

impl ViewerSection
{
    /// Whether the section lists what no other section does.
    pub fn is_remainder(&self) -> bool
    {
        return self.match_roles.is_empty() && self.match_extensions.is_empty() && !self.loader_files;
    }

    pub fn matches(&self, target_lower: &str) -> bool
    {
        if self
            .match_roles
            .iter()
            .any(|role| return crate::component_matching::component_rule_matches_role(target_lower, role))
        {
            return true;
        }
        let name = target_lower.rsplit('/').next().unwrap_or(target_lower);
        return has_extension(target_lower, &self.match_extensions)
            || (self.loader_files && crate::declared_names::is_loader_proxy_file_name(name));
    }
}

fn has_extension(target_lower: &str, extensions: &[String]) -> bool
{
    let name = target_lower.rsplit('/').next().unwrap_or(target_lower);
    let Some((_, extension)) = name.rsplit_once('.') else
    {
        return false;
    };
    return extensions.iter().any(|known| return known == extension);
}
