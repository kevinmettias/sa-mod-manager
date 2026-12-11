
/// The installed `.cleo` plugins CLEO5 blacklists — superseded legacy CLEO4
/// modules plus any names in the config's `PluginBlacklist`.
fn blacklisted_plugin_paths(game_root: &Path, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let config = read_cleo_config_text(game_root);
    let blacklist = plugin_blacklist(config.as_deref());
    return cleo_plugins
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| blacklist.contains(&name.to_ascii_lowercase()))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
}

/// GXT keys defined by more than one `.fxt` file in `cleo_text/`.
fn collect_text_key_conflicts(game_root: &Path) -> Vec<TextKeyConflict>
{
    let text_dir = game_root.join("CLEO").join("cleo_text");
    let files = list_matching(&text_dir, |path| has_extension_equal_to(path, "fxt")).unwrap_or_default();
    let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in &files
    {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<fxt>")
            .to_string();
        for key in parse_text_keys(&text)
        {
            let providers = by_key.entry(key).or_default();
            if providers.last() != Some(&name)
            {
                providers.push(name.clone());
            }
        }
    }
    return by_key
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(key, files)| TextKeyConflict { key, files })
        .collect();
}
