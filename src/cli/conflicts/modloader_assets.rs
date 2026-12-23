//! `ModLoader` asset conflicts between sandbox folders, which the file conflicts cannot show.


/// ModLoader asset conflicts printed by the `conflicts` command. Two sandbox
/// folders providing one asset never share a path, so the file conflicts
/// cannot show them; ModLoader keeps the highest-priority copy, or merges a
/// data file entry by entry.
pub(crate) fn print_modloader_asset_conflicts(conflicts: &[crate::planning::ModLoaderConflict])
{
    if conflicts.is_empty()
    {
        return;
    }
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    println!(
        "{} {loader_label} asset conflict(s) (the highest priority wins when the game starts):",
        conflicts.len()
    );
    for conflict in conflicts
    {
        let folders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        let winner = conflict.contenders.first().map(|contender| contender.folder.as_str()).unwrap_or("");
        let note = if conflict.mergeable
        {
            format!(" [mergeable: {loader_label} merges entries]")
        }
        else if conflict.ambiguous
        {
            " [tied priority: the winner is unspecified]".to_string()
        }
        else
        {
            String::new()
        };
        println!("  {} -> winner {winner} (by priority: {}){note}", conflict.asset, folders.join(", "));
    }
}
