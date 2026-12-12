
    #[test]
    fn only_an_ignore_entry_the_profile_uses_clears_an_ignore_file_rule()
    {
        // Any mention of the file anywhere in modloader.ini (a comment, a
        // longer file name, another profile's IgnoreFiles) counted as ignored,
        // so the finding vanished while ModLoader still loaded both copies.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-ini-ignore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let rosa_source = state.join("library").join("rosa_evolved_june").join("source");
        fs::create_dir_all(&rosa_source).fixture("create fixture");
        fs::write(rosa_source.join("weapon.dat"), b"weapon").fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::to_string(&serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [
                    {"id": "immersive_weapons_pack-1", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": "immersive/mod.json"},
                    {"id": "rosa_evolved_june", "enabled": true, "load_order": SAMPLE_SECOND_LOAD_ORDER, "config": "rosa/mod.json"}
                ]
            }))
            .fixture("serialize"),
        )
        .fixture("write fixture");
        fs::create_dir_all(root.join("modloader")).fixture("create fixture");
        let ini = root.join("modloader").join("modloader.ini");
        let fires = || {
            check_profile_compat(&root, "p")
                .fixture("check")
                .iter()
                .any(|finding| finding.rule == "immersive-weapons-rosa-weapon-dat")
        };
        let unrelated = "[Folder.Config]\nProfile = Mine\n\n\
                         [Profiles.Mine.Priority]\n; weapon.dat ships twice\n\
                         rosa = 60\n\n[Profiles.Mine.IgnoreFiles]\nold_weapon.dat\n\n\
                         [Profiles.Other.IgnoreFiles]\nweapon.dat\n";
        fs::write(&ini, unrelated).fixture("write ini");
        assert!(fires(), "no entry the profile uses ignores weapon.dat");

        // The managed profile inherits the active one; a glob counts too.
        fs::write(&ini, format!("{unrelated}\n[Profiles.Mine.IgnoreFiles]\nWEAPON.DAT\n"))
            .fixture("write ini");
        assert!(!fires(), "the inherited active profile ignores it");
        fs::write(&ini, format!("{unrelated}\n[Profiles.SAMM_p.IgnoreFiles]\n*.dat\n"))
            .fixture("write ini");
        assert!(!fires(), "the managed profile's glob ignores it");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
