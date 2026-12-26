//! Grouping one category's entries into labeled groups for its viewer.

use super::{BTreeMap, ContentEntry, LoaderFolders};
use crate::model::ViewerGrouping;

/// The label of files that lie in no folder.
const GAME_FOLDER_LABEL: &str = "Game folder";

/// Split entries (already filtered to one category) into the groups the
/// category's viewer asks for, ordered by label. Rows keep their order.
/// Without a grouping every entry is in one group without a label.
pub(crate) fn group_entries<'a>(
    group_by: ViewerGrouping,
    entries: &[&'a ContentEntry],
    loader_folders: &LoaderFolders,
) -> Vec<(String, Vec<&'a ContentEntry>)>
{
    let mut groups: BTreeMap<String, Vec<&'a ContentEntry>> = BTreeMap::new();
    for entry in entries
    {
        groups.entry(group_label(group_by, entry, loader_folders)).or_default().push(entry);
    }
    return groups.into_iter().collect();
}

fn group_label(group_by: ViewerGrouping, entry: &ContentEntry, loader_folders: &LoaderFolders) -> String
{
    return match group_by
    {
        ViewerGrouping::None => String::new(),
        ViewerGrouping::Winner => entry.winner().to_string(),
        ViewerGrouping::Folder => entry
            .target
            .rsplit_once('/')
            .map_or(GAME_FOLDER_LABEL, |(folder, _)| return folder)
            .to_string(),
        ViewerGrouping::RuntimeFolder => loader_folders.group_label(&entry.target),
    };
}
