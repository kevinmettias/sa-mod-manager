#[cfg(test)]
mod explain_spelling_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_target_typed_from_the_game_folder_is_explained()
    {
        // In a shell at the game folder, tab completion types `.\shared.asi`.
        // `explain shared.asi` named its providers and winner, but the same
        // file typed with `./` or `.\` matched nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-explain-spelling-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&root).fixture("create state");
        let source = root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create payload");
        fs::write(source.join("payload").join("shared.asi"), b"asi").fixture("write payload");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "payload", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");

        for query in ["shared.asi", "./shared.asi", ".\\shared.asi", "./SHARED.ASI"]
        {
            let explanation = explain_target_with_diff(&root, "default", query, DifferenceDetail::Omit)
                .fixture("explain");
            assert_eq!(explanation.matches.len(), 1, "{query} names the deployed file");
            assert_eq!(explanation.matches[0].winner, "m", "{query}");
        }
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
