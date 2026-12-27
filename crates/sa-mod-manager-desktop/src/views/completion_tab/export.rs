//! "Export…": what the tab lists now, written to a file the user names.

use super::listing::ItemGroup;
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, CompletionPanelState, ManagerWindow};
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
    exported.notes.push(what_is_listed(panel, grouping, checklist.data.progress.tells_needed(), checklist.report.story.is_some()));
    let groups = groups.iter().filter(|group| return !group.items.is_empty());
    exported.notes.extend(groups.clone().filter_map(|group| return Some(format!("{}: {}", group.name, group.note.as_ref()?))));
    exported.groups = groups.map(ItemGroup::exported).collect();
    return exported;
}

fn what_is_listed(panel: &CompletionPanelState, grouping: ChecklistGrouping, tells_needed: bool, has_story: bool) -> String
{
    let mut listed = format!(
        "Listed: {}, {}",
        match panel.filter.where_told(has_story)
        {
            ChecklistFilter::ToDo => "what is left to do",
            ChecklistFilter::Now => "what can be done now",
            ChecklistFilter::Ending => "what can be done now and ends later in the story",
            ChecklistFilter::Missed => "what can no longer be done",
            ChecklistFilter::All => "everything",
            ChecklistFilter::Done => "what is done",
        },
        match grouping
        {
            ChecklistGrouping::Category => "by category",
            ChecklistGrouping::Area => "by district",
            ChecklistGrouping::Region => "by region",
            ChecklistGrouping::Nearest => "the nearest first",
            ChecklistGrouping::Story => "by the part of the story it opens in",
            ChecklistGrouping::Person => "by who gives it",
        }
    );
    if let Some(region) = panel.region.as_ref().filter(|_| return grouping != ChecklistGrouping::Region)
    {
        listed.push_str(&format!(", only in {region}"));
    }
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

impl ManagerWindow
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
        let by_category = what_is_listed(&panel, ChecklistGrouping::Category, true, true);
        assert_eq!(by_category, "Listed: what is left to do, by category");
        panel.filter = ChecklistFilter::All;
        panel.counted_only = true;
        panel.search = " tag ".to_string();
        assert_eq!(
            what_is_listed(&panel, ChecklistGrouping::Area, true, true),
            "Listed: everything, by district, only what the game's own 100% needs, found with \"tag\""
        );
        let untold = what_is_listed(&panel, ChecklistGrouping::Area, false, true);
        assert_eq!(untold, "Listed: everything, by district, found with \"tag\"");
        panel.search.clear();
        panel.region = Some("Harbour".to_string());
        let there = what_is_listed(&panel, ChecklistGrouping::Category, false, true);
        assert_eq!(there, "Listed: everything, by category, only in Harbour");
        panel.region = None;
        panel.filter = ChecklistFilter::Ending;
        let ending = what_is_listed(&panel, ChecklistGrouping::Story, false, true);
        assert_eq!(ending, "Listed: what can be done now and ends later in the story, by the part of the story it opens in");
        // A game that tells no story lists what is left instead.
        assert_eq!(what_is_listed(&panel, ChecklistGrouping::Category, false, false), "Listed: what is left to do, by category");
    }
}
