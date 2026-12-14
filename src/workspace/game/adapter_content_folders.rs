//! File counts for the content folders of a game other than GTA SA.

use super::{Path, GameAdapterId, collect_files_recursive};

/// The adapter's own content folders and how many files each holds.
pub(super) fn print_adapter_content_folders(game_root: &Path, adapter: GameAdapterId)
{
    let folders: &[&str] = match adapter.adopt_style()
    {
        crate::game::AdoptStyle::Loose(folders) => folders,
        _ => &[],
    };
    if folders.is_empty()
    {
        return;
    }
    println!();
    for folder in folders
    {
        let path = game_root.join(folder);
        let count = collect_files_recursive(&path)
            .map(|files| files.len())
            .unwrap_or(0);
        println!("{:28} {} file(s)", format!("{folder}/"), count);
    }
}
