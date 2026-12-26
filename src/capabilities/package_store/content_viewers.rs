//! The `[[viewer]]` descriptions of `categories.toml`, and how a category names
//! the one it uses.

use super::{optional_bool_flag, optional_extension_vocabulary, optional_string_list, required_text};
use crate::model::{
    CompanionFiles, ContentViewer, DEFAULT_VIEWER_ID, RuntimeCapability, ViewerBadge, ViewerColumn,
    ViewerColumnKind, ViewerGrouping, ViewerSection,
};
use crate::prelude::*;

const MAX_SECTIONS: usize = 16;
/// The longest title, heading or note a viewer may show.
const MAX_TEXT_CHARS: usize = 400;
/// The companion list that takes every file with the row's name.
const ANY_EXTENSION: &str = "*";

const VIEWER_FIELDS: [&str; 5] = ["id", "group_by", "priority_source", "badges", "section"];
const SECTION_FIELDS: [&str; 9] = [
    "title",
    "note",
    "empty_text",
    "show_empty",
    "match_roles",
    "match_extensions",
    "loader_files",
    "companion_extensions",
    "columns",
];
const COLUMN_FIELDS: [&str; 3] = ["show", "label", "hint"];

/// The viewers one package describes, by id.
pub(super) struct DeclaredViewers
{
    viewers: BTreeMap<String, ContentViewer>,
}

impl DeclaredViewers
{
    pub(super) fn parse(path: &Path, root: &toml::Table) -> Result<Self, String>
    {
        let mut viewers = BTreeMap::new();
        for table in tables(root, "viewer").map_err(|reason| return format!("{} {reason}", path.display()))?
        {
            let viewer = parse_viewer(path, table)?;
            let id = viewer.id.clone();
            if viewers.insert(id.clone(), viewer).is_some()
            {
                return Err(format!("viewer `{id}` is declared twice"));
            }
        }
        return Ok(Self { viewers });
    }

    /// The viewer the category `category` names, or the default when it names
    /// none.
    pub(super) fn for_category(&self, category: &str, table: &toml::Table) -> Result<ContentViewer, String>
    {
        let Some(value) = table.get("viewer") else
        {
            return Ok(ContentViewer::grouped());
        };
        let Some(id) = value.as_str().map(str::trim) else
        {
            return Err(format!("category `{category}` viewer must be a string"));
        };
        if id == DEFAULT_VIEWER_ID
        {
            return Ok(ContentViewer::grouped());
        }
        return self.viewers.get(id).cloned().ok_or_else(|| {
            let mut known: Vec<&str> = self.viewers.keys().map(String::as_str).collect();
            known.push(DEFAULT_VIEWER_ID);
            return format!(
                "category `{category}` uses viewer `{id}`, which this file does not describe in a [[viewer]] entry (known viewers: {})",
                known.join(", ")
            );
        });
    }
}

/// The host mechanisms a category's files take part in.
pub(super) fn category_capabilities(
    category: &str,
    table: &toml::Table,
) -> Result<Vec<RuntimeCapability>, String>
{
    let mut capabilities = Vec::new();
    for id in optional_string_list(table, "capabilities")?
    {
        let Some(capability) = RuntimeCapability::from_id(id.trim()) else
        {
            return Err(format!(
                "category `{category}` capability `{id}` is not supported; use {}",
                RuntimeCapability::ALL.map(RuntimeCapability::id).join(" or ")
            ));
        };
        if !capabilities.contains(&capability)
        {
            capabilities.push(capability);
        }
    }
    return Ok(capabilities);
}

fn parse_viewer(path: &Path, table: &toml::Table) -> Result<ContentViewer, String>
{
    let id = required_text(table, "id")?.trim().to_string();
    crate::model::validate_viewer_id(&id)?;
    if id == DEFAULT_VIEWER_ID
    {
        return Err(format!("viewer `{id}` is the host's own; describe yours under another id"));
    }
    let named = |reason: String| return format!("viewer `{id}`: {reason}");
    refuse_unknown_fields(table, &VIEWER_FIELDS).map_err(named)?;
    let group_by = match table.get("group_by")
    {
        None => ViewerGrouping::None,
        Some(value) => selected(value, "group_by", ViewerGrouping::from_id, &ViewerGrouping::ALL.map(ViewerGrouping::id))
            .map_err(named)?,
    };
    let priority_source = match table.get("priority_source")
    {
        None => None,
        Some(value) => Some(
            selected(
                value,
                "priority_source",
                |id| return RuntimeCapability::from_id(id).filter(|source| return *source == RuntimeCapability::FolderPriorities),
                &[RuntimeCapability::FolderPriorities.id()],
            )
            .map_err(named)?,
        ),
    };
    if priority_source.is_some() && group_by != ViewerGrouping::RuntimeFolder
    {
        return Err(named(format!(
            "`priority_source` orders the groups of `group_by = \"{}\"`",
            ViewerGrouping::RuntimeFolder
        )));
    }
    let mut badges = Vec::new();
    for badge in optional_string_list(table, "badges").map_err(named)?
    {
        let Some(badge) = ViewerBadge::from_id(badge.trim()) else
        {
            return Err(named(format!(
                "badge `{badge}` is not supported; use {}",
                ViewerBadge::ALL.map(ViewerBadge::id).join(" or ")
            )));
        };
        badges.push(badge);
    }
    if !badges.is_empty() && group_by == ViewerGrouping::None
    {
        return Err(named("`badges` belong to the header of a group; name a `group_by`".to_string()));
    }
    if badges.contains(&ViewerBadge::Priority) && priority_source.is_none()
    {
        return Err(named("the `priority` badge needs a `priority_source`".to_string()));
    }
    let sections = parse_sections(path, table).map_err(named)?;
    return Ok(ContentViewer { id: id.clone(), group_by, priority_source, badges, sections });
}

fn parse_sections(path: &Path, table: &toml::Table) -> Result<Vec<ViewerSection>, String>
{
    let entries = tables(table, "section")?;
    if entries.len() > MAX_SECTIONS
    {
        return Err(format!("describes {} sections; at most {MAX_SECTIONS} are shown", entries.len()));
    }
    let mut sections = Vec::with_capacity(entries.len());
    for entry in &entries
    {
        let title = one_line(entry, "title")?.ok_or_else(|| return "a section needs a `title`".to_string())?;
        sections.push(
            parse_section(path, entry, &title).map_err(|reason| return format!("section `{title}`: {reason}"))?,
        );
    }
    let early = sections.iter().rev().skip(1).find(|section| return section.is_remainder());
    if let Some(section) = early
    {
        return Err(format!(
            "section `{}` has no match rule, so it lists what no other section does; it must be the last",
            section.title
        ));
    }
    return Ok(sections);
}

fn parse_section(path: &Path, table: &toml::Table, title: &str) -> Result<ViewerSection, String>
{
    refuse_unknown_fields(table, &SECTION_FIELDS)?;
    let empty_text = one_line(table, "empty_text")?;
    let show_empty = optional_bool_flag(table, "show_empty")? || empty_text.is_some();
    let mut match_roles = Vec::new();
    for role in optional_string_list(table, "match_roles")?
    {
        let role = role.trim().to_ascii_lowercase();
        if role.is_empty()
        {
            return Err("`match_roles` has an empty role".to_string());
        }
        match_roles.push(role);
    }
    let listed = optional_string_list(table, "companion_extensions")?;
    let companions = match listed.as_slice()
    {
        [] => CompanionFiles::None,
        [only] if only.trim() == ANY_EXTENSION => CompanionFiles::Any,
        _ => CompanionFiles::WithExtension(optional_extension_vocabulary(table, path, "companion_extensions")?),
    };
    let columns = parse_columns(table)?;
    let shows_companions =
        columns.iter().any(|column| return column.kind == ViewerColumnKind::Companions);
    if shows_companions != (companions != CompanionFiles::None)
    {
        return Err(
            "`companion_extensions` and the `companions` column belong together: files that join a row must be shown in it"
                .to_string(),
        );
    }
    let section = ViewerSection {
        title: title.to_string(),
        note: one_line(table, "note")?,
        empty_text,
        show_empty,
        match_roles,
        match_extensions: optional_extension_vocabulary(table, path, "match_extensions")?,
        loader_files: optional_bool_flag(table, "loader_files")?,
        companions,
        columns,
    };
    if section.is_remainder() && section.companions != CompanionFiles::None
    {
        return Err("a section that lists what is left has no companions to take".to_string());
    }
    return Ok(section);
}

/// Each column is an id, or a table that also sets its heading and hint.
fn parse_columns(table: &toml::Table) -> Result<Vec<ViewerColumn>, String>
{
    let Some(value) = table.get("columns") else
    {
        return Ok(ViewerColumn::defaults());
    };
    let Some(entries) = value.as_array().filter(|entries| return !entries.is_empty()) else
    {
        return Err("`columns` must be a list of columns".to_string());
    };
    let known = ViewerColumnKind::ALL.map(ViewerColumnKind::id);
    let mut columns: Vec<ViewerColumn> = Vec::with_capacity(entries.len());
    for entry in entries
    {
        let column = match entry
        {
            toml::Value::Table(settings) =>
            {
                refuse_unknown_fields(settings, &COLUMN_FIELDS)?;
                let show = settings.get("show").ok_or_else(|| return "a column needs a `show` id".to_string())?;
                let mut column =
                    ViewerColumn::of(selected(show, "show", ViewerColumnKind::from_id, &known)?);
                if let Some(label) = one_line(settings, "label")?
                {
                    column.label = label;
                }
                if let Some(hint) = optional_line(settings, "hint")?
                {
                    column.hint = hint;
                }
                column
            }
            id => ViewerColumn::of(selected(id, "columns", ViewerColumnKind::from_id, &known)?),
        };
        if columns.iter().any(|other| return other.kind == column.kind)
        {
            return Err(format!("column `{}` is listed twice", column.kind));
        }
        columns.push(column);
    }
    return Ok(columns);
}

/// The value a field selects from a fixed vocabulary.
fn selected<T>(
    value: &toml::Value,
    field: &str,
    from_id: impl Fn(&str) -> Option<T>,
    known: &[&str],
) -> Result<T, String>
{
    let Some(id) = value.as_str().map(str::trim) else
    {
        return Err(format!("`{field}` must name one of {}", known.join(", ")));
    };
    return from_id(id)
        .ok_or_else(|| return format!("`{field}` value `{id}` is not supported; use {}", known.join(", ")));
}

fn tables<'a>(table: &'a toml::Table, key: &str) -> Result<Vec<&'a toml::Table>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(Vec::new());
    };
    return value
        .as_array()
        .and_then(|entries| return entries.iter().map(toml::Value::as_table).collect())
        .ok_or_else(|| return format!("field `{key}` must be [[{key}]] entries"));
}

/// An optional text of one line, which may be empty.
fn optional_line(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let text = value.as_str().map(str::trim).filter(|text| {
        return text.chars().count() <= MAX_TEXT_CHARS && !text.chars().any(char::is_control);
    });
    return text
        .map(|text| return Some(text.to_string()))
        .ok_or_else(|| return format!("`{key}` must be one line of at most {MAX_TEXT_CHARS} characters"));
}

/// As `optional_line`, refusing an empty text.
fn one_line(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let line = optional_line(table, key)?;
    if line.as_deref() == Some("")
    {
        return Err(format!("`{key}` must not be empty"));
    }
    return Ok(line);
}

fn refuse_unknown_fields(table: &toml::Table, known: &[&str]) -> Result<(), String>
{
    for key in table.keys()
    {
        if !known.contains(&key.as_str())
        {
            return Err(format!("field `{key}` is not known; use {}", known.join(", ")));
        }
    }
    return Ok(());
}

#[cfg(test)]
mod tests;
