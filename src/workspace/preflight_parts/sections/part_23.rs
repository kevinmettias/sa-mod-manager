    #[test]
    fn a_folder_the_inherited_modloader_profile_skips_is_reported()
    {
        // The run's ModLoader profile inherits the user's active one, and
        // ModLoader adds a parent's IgnoreMods to its child's: no child can
        // load a folder its parent ignores. A parent's ExcludeAllMods is
        // inherited as well, and then only its IncludeMods load. An enabled
        // mod in either case was copied by every run and never loaded, and
        // preflight said nothing.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-inherited-ignore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::create_dir_all(root.join("modloader")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
        fs::write(root.join("modloader.asi"), b"asi").fixture("write fixture");
        let source = state.join("library").join("skygfx").join("source");
        fs::create_dir_all(source.join("SkyGfx")).fixture("create fixture");
        fs::write(source.join("SkyGfx").join("skygfx.asi"), b"asi").fixture("write fixture");
        let config = state.join("mods").join("skygfx").join("mod.json");
        fs::create_dir_all(state.join("mods").join("skygfx")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "skygfx", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "SkyGfx", "target": "modloader/SkyGfx", "kind": "modloader", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "skygfx", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let ini = root.join("modloader").join("modloader.ini");
        let warned = |root: &Path, needle: &str| {
            let outcome = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
            return outcome
                .warnings
                .iter()
                .any(|line| line.contains("SkyGfx") && line.contains(needle));
        };

        // The user switched a folder pattern off in their own profile.
        fs::write(&ini, "[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nsky*\r\n")
            .fixture("write fixture");
        assert!(warned(&root, "IgnoreMods"), "the inherited ignore is named");
        assert!(warned(&root, "`sky*`"), "the entry to remove is named as written");

        // The user's profile loads only what it includes; its parent sets that.
        fs::write(
            &ini,
            "[Profiles.Base.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.Config]\r\nParents = Base\r\n\r\n[Profiles.Default.IncludeMods]\r\nOther Mod\r\n",
        )
        .fixture("write fixture");
        assert!(warned(&root, "ExcludeAllMods"), "the inherited exclusion is named");

        // Included by name, in any case, the folder loads.
        fs::write(
            &ini,
            "[Profiles.Default.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.IncludeMods]\r\nskygfx\r\n",
        )
        .fixture("write fixture");
        assert!(!warned(&root, "ExcludeAllMods"), "an included folder loads");

        // Nothing ignores it: no warning.
        fs::write(&ini, "[Profiles.Default.IgnoreMods]\r\nOther Mod\r\n").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("SkyGfx")),
            "a folder nothing ignores is not reported: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
