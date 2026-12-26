//! The one viewer every content category uses: collapsing groups and titled
//! tables, as the category's package describes them.

use super::{
    CARD_VERTICAL_GAP, ContentEntry, MODLOADER_DEFAULT_PRIORITY, ModLoaderPriorities, group_entries,
    viewer_table,
};
use crate::model::{ContentViewer, ViewerBadge, ViewerColumn, ViewerGrouping};
use crate::planning::{LoaderFolders, SectionRows, viewer_sections};
use eframe::egui;

/// Every group starts open up to this many, so small profiles read at a
/// glance; longer lists start collapsed.
const DEFAULT_OPEN_GROUP_LIMIT: usize = 8;

/// The heading of files the viewer describes no section for.
const UNDESCRIBED_TITLE: &str = "other files";

/// What a viewer needs beyond the files themselves.
#[derive(Clone, Copy)]
pub(in crate::ui::views) struct ViewerStyle<'a>
{
    /// Keeps the widgets of two categories apart.
    pub(in crate::ui::views) key: &'a str,
    pub(in crate::ui::views) conflict_color: egui::Color32,
    /// What the viewer's priority source says, when it could be read.
    pub(in crate::ui::views) priorities: Option<&'a ModLoaderPriorities>,
    /// Where files grouped by the runtime's folders have them.
    pub(in crate::ui::views) loader_folders: &'a LoaderFolders,
}

/// One collapsing group.
struct ViewerGroup<'a>
{
    label: String,
    priority: Option<i32>,
    rows: Vec<&'a ContentEntry>,
}

/// Show `rows` as `viewer` describes.
pub(in crate::ui::views) fn declared_viewer(
    ui: &mut egui::Ui,
    viewer: &ContentViewer,
    rows: &[&ContentEntry],
    style: ViewerStyle<'_>,
)
{
    if viewer.group_by == ViewerGrouping::None
    {
        section_tables(ui, &format!("content_grid_{}", style.key), viewer, rows, style);
        return;
    }
    let groups = ordered_groups(viewer, rows, style);
    let default_open = groups.len() <= DEFAULT_OPEN_GROUP_LIMIT;
    for group in groups
    {
        let id = format!("{}_{}", style.key, group.label);
        egui::CollapsingHeader::new(group_header(viewer, &group))
            .id_salt(format!("content_group_{id}"))
            .default_open(default_open)
            .show(ui, |ui| {
                section_tables(ui, &format!("content_grid_{id}"), viewer, &group.rows, style);
            });
    }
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
            .unwrap_or(MODLOADER_DEFAULT_PRIORITY)
            .cmp(&right.priority.unwrap_or(MODLOADER_DEFAULT_PRIORITY))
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
        header.push_str(&format!(" — priority {priority}"));
    }
    header.push_str(&format!(" — {} files", group.rows.len()));
    let conflicts = group.rows.iter().filter(|entry| return entry.is_conflict()).count();
    if conflicts > 0 && viewer.badges.contains(&ViewerBadge::Conflicts)
    {
        header.push_str(&format!(", {conflicts} conflicts"));
    }
    return header;
}

/// The viewer's sections, one titled table each.
fn section_tables(
    ui: &mut egui::Ui,
    id: &str,
    viewer: &ContentViewer,
    rows: &[&ContentEntry],
    style: ViewerStyle<'_>,
)
{
    if viewer.sections.is_empty()
    {
        for all in viewer_sections(viewer, rows)
        {
            viewer_table(ui, id, &ViewerColumn::defaults(), &all.rows, style.conflict_color);
        }
        return;
    }
    let mut shown = 0usize;
    for (index, section) in viewer_sections(viewer, rows).into_iter().enumerate()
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
        section_table(ui, &format!("{id}_{index}"), &section, style.conflict_color);
    }
}

fn section_table(
    ui: &mut egui::Ui,
    id: &str,
    section: &SectionRows<'_>,
    conflict_color: egui::Color32,
)
{
    let title = section.section.map_or(UNDESCRIBED_TITLE, |declared| return declared.title.as_str());
    ui.strong(format!("{} {title}", section.rows.len()));
    let Some(declared) = section.section else
    {
        viewer_table(ui, id, &ViewerColumn::defaults(), &section.rows, conflict_color);
        return;
    };
    if let Some(empty) = declared.empty_text.as_ref().filter(|_| return section.rows.is_empty())
    {
        ui.weak(empty);
        return;
    }
    if let Some(note) = &declared.note
    {
        ui.weak(note);
    }
    viewer_table(ui, id, &declared.columns, &section.rows, conflict_color);
}
