#[cfg(test)]
mod run_base_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_patch_previews_against_the_file_the_run_patches()
    {
        // A run applies a profile's patches after it copies the mods, so the
        // copy a mod ships is what the run patches. The preview read the file
        // in the game folder instead: it reported a patch that matches the
        // mod's copy as matching nothing, and one whose target only a mod
        // provides as missing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-patch-run-base-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("settings.ini"), "max=100\n").fixture("write vanilla settings");
        ensure_state(&root).fixture("create state");
        create_profile(&root, "p").fixture("create profile");
        let payload = root.join("sources").join("m").join("payload").join("data");
        fs::create_dir_all(&payload).fixture("create payload");
        fs::write(payload.join("settings.ini"), "max=200\n").fixture("write the mod's settings");
        fs::write(payload.join("new.ini"), "[main]\na=1\n").fixture("write the mod's new file");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        let mod_json = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": root.join("sources").join("m").display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "payload", "target": ".", "kind": "direct-managed", "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write mod.json");
        add_mod_to_profile_json(&root, "p", &config).fixture("add the mod");
        for (target, operation, match_text, line, key, value) in [
            ("data/settings.ini", "replace-line", Some("max=200"), Some("max=300"), None, None),
            ("data/new.ini", "set-key", None, None, Some("a"), Some("2")),
        ]
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "p",
                target,
                operation,
                match_text,
                line,
                key,
                value,
                section: None,
            })
            .fixture("add patch");
        }

        let settings = preview_profile_patch(&root, "p", "data/settings.ini").fixture("preview settings");
        let added = preview_profile_patch(&root, "p", "data/new.ini").fixture("preview the mod's file");

        assert_eq!(settings.applied, 1, "the mod's copy is what the run patches: {:?}", settings.unmatched);
        assert!(settings.added.iter().any(|line| line.text == "max=300"), "{:?}", settings.added);
        assert!(added.exists, "a mod provides the file the run patches");
        assert_eq!(added.applied, 1, "{:?}", added.unmatched);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
