#[cfg(test)]
mod run_base_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    /// Each patch the fixture adds, with its optional match and set fields.
    type PatchCase<'a> = (
        &'a str,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
    );
    const SAMPLE_PATCH_CASES: [PatchCase<'static>; 2] = [
        ("data/settings.ini", "replace-line", Some("max=200"), Some("max=300"), None, None),
        ("data/new.ini", "set-key", None, None, Some("a"), Some("2")),
    ];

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
        for (target, operation, match_text, line, key, value) in SAMPLE_PATCH_CASES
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


    #[test]
    fn edits_to_one_file_in_two_unicode_cases_share_one_list()
    {
        // NTFS folds case beyond ASCII, so `ДАННЫЕ/x.ini` and `данные/x.ini`
        // are one file. Patch targets were compared ASCII-only: the edits
        // became two lists, a run patched the file once per list in key order
        // rather than in the order the edits were added, and clearing one
        // spelling left the other's edits in place.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-patch-unicode-target-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("данные")).fixture("create data dir");
        fs::write(root.join("данные").join("x.ini"), "max=100\n").fixture("write target");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create profiles");
        crate::workspace::write_profile_json(&root, &ProfileJson { name: "p".to_string(), ..Default::default() })
            .fixture("write profile");
        for (target, match_text, line) in edits_to_one_file_in_two_unicode_cases_share_one_list_cases()
        {
            add_profile_patch(AddProfilePatch {
                game_root: &root,
                profile_name: "p",
                target,
                operation: "replace-line",
                match_text: Some(match_text),
                line: Some(line),
                key: None,
                value: None,
                section: None,
            })
            .fixture("add patch");
        }

        let listed = list_profile_patches(&root, "p").fixture("list");

        assert_eq!(listed.keys().collect::<Vec<_>>(), vec!["данные/x.ini"], "one target for one file");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `edits_to_one_file_in_two_unicode_cases_share_one_list`, declared apart from the logic that reads them.
    fn edits_to_one_file_in_two_unicode_cases_share_one_list_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![("данные/x.ini", "max=100", "max=200"), ("ДАННЫЕ/x.ini", "max=200", "max=300")];
    }
}
