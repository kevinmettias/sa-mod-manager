//! The one viewer every content category uses: collapsing groups and titled
//! tables, as the category's package describes them.

use super::{
    CARD_VERTICAL_GAP, ContentEntry, FolderLoaderPriorities, group_entries,
    TableLook, viewer_table,
};
use crate::model::{ContentViewer, ViewerBadge, ViewerColumn, ViewerGrouping};
use crate::planning::{LoaderFolders, SectionRows, viewer_sections};
use eframe::egui;
use super::super::cards::fold;
use super::super::hint::Explained;
use super::super::hints;
use super::super::page_parts::{counted, thousands, told};
use crate::theme;

/// Every group starts open up to this many, so small profiles read at a
/// glance; longer lists start collapsed.
const DEFAULT_OPEN_GROUP_LIMIT: usize = 8;

/// The heading of files the viewer describes no section for.
const UNDESCRIBED_TITLE: &str = "other files";

/// What stands under a heading without files, where the package has no words for it.
const NO_FILES: &str = "None in this profile.";

/// What a viewer needs beyond the files themselves.
#[derive(Clone, Copy)]
pub(in crate::views) struct ViewerStyle<'a>
{
    /// Keeps the widgets of two categories apart.
    pub(in crate::views) key: &'a str,
    pub(in crate::views) look: TableLook<'a>,
    /// What the viewer's priority source says, when it could be read.
    pub(in crate::views) priorities: Option<&'a FolderLoaderPriorities>,
    /// Where files grouped by the runtime's folders have them.
    pub(in crate::views) loader_folders: &'a LoaderFolders,
}

/// One collapsing group.
struct ViewerGroup<'a>
{
    label: String,
    priority: Option<i32>,
    rows: Vec<&'a ContentEntry>,
}

/// Show `rows` as `viewer` describes.
pub(in crate::views) fn declared_viewer(
    ui: &mut egui::Ui,
    viewer: &ContentViewer,
    rows: &[&ContentEntry],
    style: ViewerStyle<'_>,
)
{
    if viewer.group_by == ViewerGrouping::None
    {
        section_tables(ui, viewer, rows, style);
        return;
    }
    let groups = ordered_groups(viewer, rows, style);
    let default_open = groups.len() <= DEFAULT_OPEN_GROUP_LIMIT;
    for group in groups
    {
        let id = format!("{}_{}", style.key, group.label);
        let folded = fold(group_header(viewer, &group))
            .id_salt(format!("content_group_{id}"))
            .default_open(default_open)
            .show(ui, |ui| {
                section_tables(ui, viewer, &group.rows, style);
            });
        folded.header_response.explained(hints::content::GROUP.named(group.label.as_str()).now(told_of_group(viewer, &group)));
    }
}

/// In words: what the files of a group have in common, and the number the loader goes by.
fn told_of_group(viewer: &ContentViewer, group: &ViewerGroup<'_>) -> String
{
    let mut told = match viewer.group_by
    {
        ViewerGrouping::None => "",
        ViewerGrouping::Winner => "The files that this mod wins",
        ViewerGrouping::Folder => "The files in this folder of the game",
        ViewerGrouping::RuntimeFolder => "The files in this folder of the mod loader",
    }
    .to_string();
    if viewer.badges.contains(&ViewerBadge::Priority)
    {
        told.push_str(&match group.priority
        {
            Some(priority) => format!("\nPriority {priority}: where two folders have the same file, the higher number wins"),
            None => "\nThe number that the loader goes by could not be read".to_string(),
        });
    }
    return told;
}

/// The viewer's groups by label, or by priority where the viewer names a
/// source: the order the runtime applies them in.
fn ordered_groups<'a>(
    viewer: &ContentViewer,
    rows: &[&'a ContentEntry],
    style: ViewerStyle<'_>,
) -> Vec<ViewerGroup<'a>>
{
    let priorities = style.priorities.filter(|_| return viewer.priority_source.is_some());
    let mut groups: Vec<ViewerGroup<'a>> = group_entries(viewer.group_by, rows, style.loader_folders)
        .into_iter()
        .map(|(label, rows)| {
            let priority = priorities.map(|table| return table.for_folder(&label));
            return ViewerGroup { label, priority, rows };
        })
        .collect();
    groups.sort_by(|left, right| {
        return left
            .priority
            .cmp(&right.priority)
            .then_with(|| return left.label.cmp(&right.label));
    });
    return groups;
}

fn group_header(viewer: &ContentViewer, group: &ViewerGroup<'_>) -> String
{
    let mut header = group.label.clone();
    if viewer.badges.contains(&ViewerBadge::Priority)
    {
        let priority = group.priority.map_or_else(|| return "—".to_string(), |value| return value.to_string());
        header.push_str(&format!("  ·  priority {priority}"));
    }
    header.push_str(&format!("  ·  {}", counted(group.rows.len(), "file", "files")));
    let conflicts = group.rows.iter().filter(|entry| return entry.is_conflict()).count();
    if conflicts > 0 && viewer.badges.contains(&ViewerBadge::Conflicts)
    {
        header.push_str(&format!("  ·  {conflicts} shared"));
    }
    return header;
}

/// The viewer's sections, one titled table each.
fn section_tables(
    ui: &mut egui::Ui,
    viewer: &ContentViewer,
    rows: &[&ContentEntry],
    style: ViewerStyle<'_>,
)
{
    if viewer.sections.is_empty()
    {
        for all in viewer_sections(viewer, rows)
        {
            viewer_table(ui, &ViewerColumn::defaults(), &all.rows, style.look);
        }
        return;
    }
    let mut shown = 0usize;
    for section in viewer_sections(viewer, rows)
    {
        let show_empty = section.section.is_some_and(|declared| return declared.show_empty);
        if section.rows.is_empty() && !show_empty
        {
            continue;
        }
        if shown > 0
        {
            ui.add_space(CARD_VERTICAL_GAP);
        }
        shown = shown.saturating_add(1);
        section_table(ui, &section, style.look);
    }
}

/// The title of a section with how many files it has.
fn section_head(ui: &mut egui::Ui, title: &str, count: usize)
{
    let mut letters = title.chars();
    let title: String = letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    ui.horizontal(|ui| {
        let name = ui.label(theme::strong(ui, &title, theme::SUBTITLE_SIZE));
        let figure = ui.label(theme::muted(ui, thousands(count)));
        name.union(figure).explained(hints::content::SECTION.named(title.as_str()));
    });
}

fn section_table(ui: &mut egui::Ui, section: &SectionRows<'_>, look: TableLook<'_>)
{
    let title = section.section.map_or(UNDESCRIBED_TITLE, |declared| return declared.title.as_str());
    section_head(ui, title, section.rows.len());
    let Some(declared) = section.section else
    {
        viewer_table(ui, &ViewerColumn::defaults(), &section.rows, look);
        return;
    };
    if section.rows.is_empty()
    {
        told(ui, declared.empty_text.as_deref().unwrap_or(NO_FILES));
        return;
    }
    if let Some(note) = &declared.note
    {
        told(ui, note);
    }
    viewer_table(ui, &declared.columns, &section.rows, look);
}
