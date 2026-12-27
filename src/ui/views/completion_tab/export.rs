//! "Export…": what the tab lists now, written to a file the user names.

use super::listing::ItemGroup;
use super::super::super::san_andreas_mod_ui::{Checklist, ChecklistFilter, ChecklistGrouping, CompletionPanelState, SanAndreasModUi};
use crate::capabilities::progress::ExportedChecklist;

/// The list as it is on screen, with a note that says what it leaves out.
pub(super) fn exported_list(
    panel: &CompletionPanelState,
    grouping: ChecklistGrouping,
    checklist: &Checklist,
    groups: &[ItemGroup],
) -> ExportedChecklist
{
    let mut exported = ExportedChecklist::headed(&checklist.data.progress, &checklist.report, &checklist.save.file_name());
    exported.notes.push(what_is_listed(panel, grouping, checklist.data.progress.tells_needed()));
    exported.notes.extend(groups.iter().filter_map(|group| return group.note.clone()));
    exported.groups = groups.iter().filter(|group| return !group.items.is_empty()).map(ItemGroup::exported).collect();
    return exported;
}

fn what_is_listed(panel: &CompletionPanelState, grouping: ChecklistGrouping, tells_needed: bool) -> String
{
    let mut listed = format!(
        "Listed: {}, {}",
        match panel.filter
        {
            ChecklistFilter::ToDo => "what is left to do",
            ChecklistFilter::All => "everything",
            ChecklistFilter::Done => "what is done",
        },
        match grouping
        {
            ChecklistGrouping::Category => "by category",
            ChecklistGrouping::Area => "by district",
            ChecklistGrouping::Nearest => "the nearest first",
        }
    );
    if panel.counted_only && tells_needed
    {
        listed.push_str(", only what the game's own 100% needs");
    }
    let search = panel.search.trim();
    if !search.is_empty()
    {
        listed.push_str(&format!(", found with \"{search}\""));
    }
    return listed;
}

impl SanAndreasModUi
{
    pub(super) fn export_checklist(&mut self, exported: &ExportedChecklist)
    {
        let chosen = rfd::FileDialog::new()
            .set_title("Export the checklist")
            .set_file_name(format!("{}-checklist.html", exported.package))
            .add_filter("Web page with boxes to tick", &["html"])
            .add_filter("Markdown", &["md"])
            .add_filter("Table for a spreadsheet", &["csv"])
            .save_file();
        let Some(path) = chosen else
        {
            return;
        };
        match exported.write(&path)
        {
            Ok(count) =>
            {
                self.last_error = None;
                self.status = format!("exported {count} checklist items: {}", path.display());
            }
            Err(error) => self.record_error(error),
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_file_says_what_the_list_leaves_out()
    {
        let mut panel = CompletionPanelState::default();
        let by_category = what_is_listed(&panel, ChecklistGrouping::Category, true);
        assert_eq!(by_category, "Listed: what is left to do, by category");
        panel.filter = ChecklistFilter::All;
        panel.counted_only = true;
        panel.search = " tag ".to_string();
        assert_eq!(
            what_is_listed(&panel, ChecklistGrouping::Area, true),
            "Listed: everything, by district, only what the game's own 100% needs, found with \"tag\""
        );
        let untold = what_is_listed(&panel, ChecklistGrouping::Area, false);
        assert_eq!(untold, "Listed: everything, by district, found with \"tag\"");
    }
}
