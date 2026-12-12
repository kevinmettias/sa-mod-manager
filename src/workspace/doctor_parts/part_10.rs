/// ModLoader folders (lowercased) a permanent install still in place wrote.
/// Such an install keeps no mod config, but its journal records every file it
/// wrote, and uninstalling it removes them: the manager manages the folder.
fn installed_modloader_folders(game_root: &Path, modloader: &Path) -> BTreeSet<String>
{
    let state = state_directory(game_root);
    let prefix = format!(
        "{}/",
        modloader.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    );
    let mut folders = BTreeSet::new();
    for txid in super::gc::permanent_installs_still_applied(game_root, &state)
    {
        let journal = state.join("journals").join(format!("{txid}.journal"));
        let Ok(text) = fs::read_to_string(&journal) else {
            continue;
        };
        for line in text.lines()
        {
            let Some(record) = line.strip_prefix("new=").or_else(|| line.strip_prefix("backup=")) else {
                continue;
            };
            let destination = unescape_value(record.split('|').next().unwrap_or_default())
                .replace('\\', "/")
                .to_lowercase();
            if let Some((folder, _)) = destination.strip_prefix(&prefix).and_then(|rest| rest.split_once('/'))
            {
                folders.insert(folder.to_string());
            }
        }
    }
    return folders;
}
