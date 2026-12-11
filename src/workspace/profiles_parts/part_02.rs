
pub(crate) struct ProfileRenameRequest<'a>
{
    pub(crate) old_name: &'a str,
    pub(crate) new_name: &'a str,
}

pub(crate) fn rename_profile(game_root: &Path, request: ProfileRenameRequest<'_>) -> Result<(), AppError>
{
    let old_name = request.old_name;
    let new_name = request.new_name;
    let old_safe = safe_name(old_name);
    if old_safe == "default"
    {
        return Err(AppError::Usage(
            "cannot rename the default profile".to_string(),
        ));
    }
    copy_profile(game_root, ProfileCopyRequest { source_name: &old_safe, dest_name: new_name })?;
    let old_profile_path = profile_json_path(game_root, &old_safe);
    fs::remove_file(old_profile_path)?;
    // The copy carries the companion files; the old name keeps none.
    retire_profile_companions(game_root, &old_safe)?;
    if read_active_profile(game_root) == old_safe
    {
        set_active_profile(game_root, &safe_name(new_name))?;
    }
    println!("renamed profile {old_safe} -> {}", safe_name(new_name));
    return Ok(());
}

pub(crate) fn delete_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    let safe = safe_name(name);
    if safe == "default"
    {
        return Err(AppError::Usage(
            "cannot delete the default profile".to_string(),
        ));
    }
    let path = profile_json_path(game_root, &safe);
    if !path.exists()
    {
        return Err(AppError::Usage(format!(
            "profile json not found: {}",
            path.display()
        )));
    }
    before_game_state_write(
        game_root,
        &format!("delete-profile:{safe}"),
        StateWriteKind::Destructive,
    )?;
    crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        std::slice::from_ref(&path),
    )?;
    fs::remove_file(&path)?;
    retire_profile_companions(game_root, &safe)?;
    if read_active_profile(game_root) == safe
    {
        set_active_profile(game_root, "default")?;
    }
    println!("deleted profile: {safe}");
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the profile under judgment is what these name.
    const SAMPLE_PRIORITY: i32 = 80;
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_DISPLACED_LOAD_ORDER: i32 = 150;
    const SAMPLE_LEGACY_COUNT: usize = 2;

    #[test]
    fn launch_defaults_apply_under_profile_settings()
    {
        // Explicit defaults keep this independent of the developer's config file.
        let defaults = vec!["-nointro".to_string()];
        // A profile with its own args ignores the default; an empty profile uses it.
        assert_eq!(
            resolve_launch_args(vec!["-window".to_string()], &defaults),
            vec!["-window".to_string()]
        );
        assert_eq!(resolve_launch_args(Vec::new(), &defaults), defaults);

        // Env merges with the config default as the base; a profile key overrides.
        let default_env = BTreeMap::from([
            ("A".to_string(), "1".to_string()),
            ("B".to_string(), "1".to_string()),
        ]);
        let profile_env = BTreeMap::from([
            ("B".to_string(), "2".to_string()),
            ("C".to_string(), "3".to_string()),
        ]);
        let merged = resolve_launch_environment(profile_env, &default_env);
        assert_eq!(merged.get("A").map(String::as_str), Some("1"));
        assert_eq!(merged.get("B").map(String::as_str), Some("2"));
        assert_eq!(merged.get("C").map(String::as_str), Some("3"));
    }

    #[test]
    fn active_profile_defaults_then_persists()
    {
        let game_root = test_root("active_profile");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");

        create_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "racing");
        remove_test_profile(&game_root);
    }

    #[test]
    fn set_active_rejects_unknown_profile()
    {
        let game_root = test_root("active_unknown");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let err = set_active_profile(&game_root, "ghost")
            .unwrap_err()
            .to_string();
        assert!(err.contains("profile json not found"));
        remove_test_profile(&game_root);
    }

    #[test]
    fn copy_rename_delete_lifecycle_and_default_is_protected()
    {
        let game_root = test_root("profile_lifecycle");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "base").expect("the test fixture is created before this assertion reads it");

        copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).expect("the test fixture is created before this assertion reads it");
        assert!(profile_json_path(&game_root, "clone").exists());
        assert!(copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).is_err()); // no clobber

        rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" }).expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "clone").exists());
        assert!(profile_json_path(&game_root, "renamed").exists());

        delete_profile(&game_root, "renamed").expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "renamed").exists());

        assert!(delete_profile(&game_root, "default").is_err());
        assert!(rename_profile(&game_root, ProfileRenameRequest { old_name: "default", new_name: "x" }).is_err());
        remove_test_profile(&game_root);
    }

    #[test]
    fn separators_and_modloader_priorities_follow_copy_rename_and_delete()
    {
        // Both live beside the profile, keyed by its name. A copy started
        // without them (its ModLoader priorities differed from the source's),
        // a rename left them under the old name, and a delete left them for a
        // later profile of the same name to inherit.
        let game_root = test_root("profile_companions");
        ensure_state(&game_root).expect("create state");
        create_profile(&game_root, "base").expect("create profile");
        let state = state_directory(&game_root);
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Visuals".to_string(),
            position: 0,
        };
        crate::workspace::write_separators(&state, "base", &[separator]).expect("write separators");
        crate::workspace::write_modloader_overrides(
            &state,
            "base",
            &BTreeMap::from([("skygfx".to_string(), SAMPLE_PRIORITY)]),
        )
        .expect("write priorities");
        let companions = |profile: &str| {
            return (
                crate::workspace::read_separators(&state, profile).len(),
                crate::workspace::read_modloader_overrides(&state, profile).get("skygfx").copied(),
            );
        };

        copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" })
            .expect("copy");
        assert_eq!(companions("clone"), (1, Some(SAMPLE_PRIORITY)), "a copy carries them");
        assert_eq!(companions("base"), (1, Some(SAMPLE_PRIORITY)), "the source keeps them");

        rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" })
            .expect("rename");
        assert_eq!(companions("renamed"), (1, Some(SAMPLE_PRIORITY)), "a rename moves them");
        assert_eq!(companions("clone"), (0, None), "nothing stays under the old name");

        delete_profile(&game_root, "renamed").expect("delete");
        create_profile(&game_root, "renamed").expect("create again");
        assert_eq!(companions("renamed"), (0, None), "a new profile starts clean");
        remove_test_profile(&game_root);
    }

    #[test]
    fn profile_display_survives_copy_and_does_not_touch_the_id()
    {
        let game_root = test_root("profile_display");
        ensure_state(&game_root).expect("create state");
        create_profile(&game_root, "base").expect("create profile");
        set_profile_display(
            &game_root,
            "base",
            Some("July Save — All Mods"),
            Some("The full July mod set."),
        )
        .expect("set display");
        let display = read_profile_display(&game_root, "base").expect("read display");
        assert_eq!(display.title.as_deref(), Some("July Save — All Mods"));
        assert_eq!(display.description.as_deref(), Some("The full July mod set."));
        assert!(profile_json_path(&game_root, "base").exists());

        copy_profile(
            &game_root,
            ProfileCopyRequest {
                source_name: "base",
                dest_name: "copy",
            },
        )
        .expect("copy profile");
        let copied = read_profile_display(&game_root, "copy").expect("read copy");
        assert_eq!(copied.title, display.title);
        assert_eq!(copied.description, display.description);
        remove_test_profile(&game_root);
    }

    #[test]
    fn deleting_active_profile_resets_active_to_default()
    {
        let game_root = test_root("delete_active");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");

        delete_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");
        remove_test_profile(&game_root);
    }

    #[test]
    fn launch_args_persist_and_survive_profile_edits()
    {
        let game_root = test_root("launch_args");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        let expected = vec!["-windowed".to_string(), "-nointro".to_string()];
        set_profile_launch_args(&game_root, "windowed", expected.clone()).expect("the test fixture is created before this assertion reads it");

        let (args, _env) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(args, expected);

        set_profile_variant(&game_root, "windowed", Some("eflc".to_string())).expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );

        // Editing the mod list (add_mod reads then rewrites) must not drop launch args.
        let config = write_minimal_mod_config(&game_root, "cleo");
        add_mod_to_profile_json(&game_root, "windowed", &config).expect("the test fixture is created before this assertion reads it");
        let (after_edit, _) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(after_edit, expected);

        // Copy carries launch args to the new profile.
        copy_profile(&game_root, ProfileCopyRequest { source_name: "windowed", dest_name: "windowed_copy" }).expect("the test fixture is created before this assertion reads it");
        let (copied, _) = profile_launch_settings(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it");
        assert_eq!(copied, expected);
        assert_eq!(
            profile_variant(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );
        set_profile_variant(&game_root, "windowed", None).expect("the test fixture is created before this assertion reads it");
        assert!(profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").is_none());
        remove_test_profile(&game_root);
    }

    #[test]
    fn adding_a_mod_the_profile_already_has_keeps_its_place_and_overrides()
    {
        // Re-adding (a storefront reinstall, a composed package re-import,
        // `profile-add`) dropped the entry and appended a fresh one: the mod
        // jumped to the end of the load order and lost its root overrides.
        let game_root = test_root("profile_readd");
        ensure_state(&game_root).expect("create state");
        create_profile(&game_root, "p").expect("create profile");
        let configs: Vec<PathBuf> = ["a", "m", "b"]
            .into_iter()
            .map(|id| write_minimal_mod_config(&game_root, id))
            .collect();
        for config in &configs
        {
            add_mod_to_profile_json(&game_root, "p", config).expect("add");
        }
        let mut profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        let entry = profile
            .mods
            .iter_mut()
            .find(|entry| entry.id == "m")
            .expect("m is in the profile");
        entry.enabled = false;
        entry.root_overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: None,
            },
        );
        write_profile_json(&game_root, &profile).expect("write profile");

        add_mod_to_profile_json(&game_root, "p", &configs[1]).expect("add again");

        let profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        let order: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["a", "m", "b"], "m keeps its place");
        let entry = profile.mods.iter().find(|entry| entry.id == "m").expect("m");
        assert!(entry.root_overrides.contains_key("payload"), "m keeps its overrides");
        assert!(entry.enabled, "adding puts it in the active set");
        remove_test_profile(&game_root);
    }

    fn write_minimal_mod_config(game_root: &Path, id: &str) -> PathBuf
    {
        let path = state_directory(game_root)
            .join("mods")
            .join(id)
            .join("mod.json");
        fs::create_dir_all(path.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
        fs::write(
            &path,
            format!(
                "{{\"version\":1,\"id\":\"{id}\",\"package\":\"pkg.zip\",\"enabled\":true,\"install_roots\":[]}}"
            ),
        )
        .expect("the test fixture is created before this assertion reads it");
        return path;
    }

    #[test]
    fn profile_json_round_trips_through_serde()
    {
        let game_root = test_root("profile_round_trip");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let mut root_overrides = BTreeMap::new();
        root_overrides.insert(
            "cleo".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: Some("CLEO_custom".to_string()),
            },
        );
        let mut launch_env = BTreeMap::new();
        launch_env.insert("SA_TEST".to_string(), "1".to_string());
        // A hand-added custom field the manager does not model.
        let mut extra = BTreeMap::new();
        extra.insert(
            "notes".to_string(),
            serde_json::Value::String("my custom profile note".to_string()),
        );
        let profile = ProfileJson {
            name: "roundtrip".to_string(),
            mods: vec![ProfileModEntry {
                id: "cleo".to_string(),
                enabled: true,
                load_order: SAMPLE_DISPLACED_LOAD_ORDER,
                config: game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join("cleo")
                    .join("mod.json"),
                root_overrides,
            }],
            launch_args: vec!["-windowed".to_string(), "-nointro".to_string()],
            launch_env,
            extra,
            game_root_override: Some(PathBuf::from("Z:/Custom Install")),
            variant: Some("iv-ce".to_string()),
            launch_executable: Some("PlayGTAIV.exe".to_string()),
            load_order_rules: vec![ProfileOrderRule {
                before: "cleo".to_string(),
                after: "modloader".to_string(),
                ..Default::default()
            }],
        };

        write_profile_json(&game_root, &profile).expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "roundtrip").expect("the test fixture is created before this assertion reads it");

        assert_eq!(read.name, profile.name);
        assert_eq!(read.launch_args, profile.launch_args);
        assert_eq!(read.launch_env, profile.launch_env);
        assert_eq!(read.variant.as_deref(), Some("iv-ce"));
        assert_eq!(read.launch_executable.as_deref(), Some("PlayGTAIV.exe"));
        assert_eq!(read.load_order_rules.len(), 1);
        assert_eq!(read.load_order_rules[0].before, "cleo");
        assert_eq!(read.mods.len(), 1);
        assert_eq!(read.mods[0].id, "cleo");
        assert!(read.mods[0].enabled);
        assert_eq!(read.mods[0].load_order, SAMPLE_DISPLACED_LOAD_ORDER);
        let over = read.mods[0].root_overrides.get("cleo").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target.as_deref(), Some("CLEO_custom"));
        // The unmodeled field survived the write/read round-trip.
        assert_eq!(
            read.extra.get("notes").and_then(serde_json::Value::as_str),
            Some("my custom profile note")
        );
        // A portable profile's explicit game root survives the round-trip instead
        // of being overwritten with the operating install.
        assert_eq!(
            read.game_root_override,
            Some(PathBuf::from("Z:/Custom Install"))
        );
        remove_test_profile(&game_root);
    }

    #[test]
    fn legacy_bare_bool_root_override_still_reads()
    {
        let game_root = test_root("legacy_override");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let path = state_directory(&game_root)
            .join("profiles")
            .join("legacy.json");
        // Old on-disk format used a bare bool for the override value.
        fs::write(
            &path,
            concat!(
                "{\n",
                "  \"name\": \"legacy\",\n",
                "  \"mods\": [\n",
                "    { \"id\": \"cleo\", \"enabled\": true, \"load_order\": 100,\n",
                "      \"config\": \"x/mod.json\", \"root_overrides\": { \"CLEO\": false } }\n",
                "  ]\n",
                "}\n"
            ),
        )
        .expect("the test fixture is created before this assertion reads it");

        let read = load_profile_for_edit(&game_root, "legacy").expect("the test fixture is created before this assertion reads it");
        let over = read.mods[0].root_overrides.get("CLEO").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target, None);
        remove_test_profile(&game_root);
    }

    #[test]
    fn ignore_files_and_priority_overrides_round_trip()
    {
        let game_root = test_root("profile_ignore");
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![ProfileModEntry {
                    id: "winner".to_string(),
                    enabled: true,
                    load_order: SAMPLE_LOAD_ORDER,
                    config: game_root.join("mods").join("winner").join("mod.json"),
                    root_overrides: BTreeMap::new(),
                }],
                ..Default::default()
            },
        )
        .expect("write profile");

        set_profile_ignore_file(&game_root, "p", "weapon.dat", ProfileModActivation::Enabled).expect("ignore");
        let profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        assert!(profile
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .map(|items| items.iter().any(|value| value.as_str() == Some("weapon.dat")))
            .unwrap_or(false));

        set_profile_ignore_file(&game_root, "p", "WEAPON.DAT", ProfileModActivation::Disabled).expect("unignore");
        let profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        assert!(!profile.extra.contains_key("ignore_files"));

        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Enabled).expect("skip");
        let profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        assert_eq!(
            profile
                .extra
                .get("skip_files")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Disabled).expect("unskip");
        assert!(!load_profile_for_edit(&game_root, "p")
            .expect("read profile")
            .extra
            .contains_key("skip_files"));

        set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("winner")).expect("winner");
        let profile = load_profile_for_edit(&game_root, "p").expect("read profile");
        assert_eq!(
            profile
                .extra
                .get("winners")
                .and_then(|value| value.get("CLEO/shared.cs"))
                .and_then(serde_json::Value::as_str),
            Some("winner")
        );
        // A winner naming a mod outside the profile would suppress every copy of
        // the destination and never materialize one, so it is rejected outright.
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("missing")).is_err());
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("  ")).is_err());
        set_profile_winner(&game_root, "p", "CLEO/shared.cs", None).expect("clear winner");
        assert!(!load_profile_for_edit(&game_root, "p")
            .expect("read profile")
            .extra
            .contains_key("winners"));

        set_profile_folder_priority(&game_root, "p", "Proper Fixes", Some(SAMPLE_PRIORITY)).expect("priority");
        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.get("Proper Fixes"), Some(&SAMPLE_PRIORITY));
        set_profile_folder_priority(&game_root, "p", "proper fixes", None).expect("clear");
        assert!(read_modloader_overrides(&state_directory(&game_root), "p").is_empty());
        remove_test_profile(&game_root);
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_test_profile(&root);
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_test_profile(path: &Path)
    {
        if path.exists()
        {
            fs::remove_dir_all(path).expect("the test fixture is created before this assertion reads it");
        }
    }

    #[test]
    fn an_edit_writes_back_to_the_profile_file_it_read()
    {
        // A profile copied in Explorer keeps the original's `name`. Editing
        // the copy must change the copy, not overwrite the original; and a
        // `name` that is a path must not move the write outside profiles/.
        let root = test_root("profile_edit_identity");
        ensure_state(&root).expect("create state");
        let profiles = state_directory(&root).join("profiles");
        fs::write(profiles.join("default.json"), r#"{"name":"default","mods":[]}"#)
            .expect("write original");
        let original = fs::read(profiles.join("default.json")).expect("read original");
        fs::write(profiles.join("copy.json"), r#"{"name":"default","mods":[]}"#)
            .expect("write copy");
        fs::write(profiles.join("dropped.json"), r#"{"name":"../escaped","mods":[]}"#)
            .expect("write dropped-in profile");

        set_profile_variant(&root, "copy", Some("eflc".to_string())).expect("edit the copy");
        assert_eq!(
            profile_variant(&root, "copy").expect("read the copy"),
            Some("eflc".to_string()),
            "the edit lands in the file that was read"
        );
        assert_eq!(
            fs::read(profiles.join("default.json")).expect("read original"),
            original,
            "the original profile is untouched"
        );

        set_profile_variant(&root, "dropped", Some("eflc".to_string()))
            .expect("edit the dropped-in profile");
        assert!(
            !state_directory(&root).join("escaped.json").exists(),
            "a profile's name never moves a write outside profiles/"
        );
        assert_eq!(
            profile_variant(&root, "dropped").expect("read"),
            Some("eflc".to_string())
        );
        remove_test_profile(&root);
    }

    #[test]
    fn a_root_override_typed_in_another_case_or_separator_still_applies()
    {
        // Roots are stored with forward slashes in their packaged case; the
        // run looks overrides up by that exact key. `cleo` or `Data\Maps`
        // typed on the command line must reach the root it names, and a
        // source no root has must be refused rather than reported as set.
        let root = test_root("profile_root_override_key");
        ensure_state(&root).expect("create state");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().expect("parent")).expect("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": root.join("m.zip").display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true},
                {"source": "Data/Maps", "target": "data/maps", "kind": "game", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).expect("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![ProfileModEntry {
                id: "m".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: config.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).expect("write profile");

        for source in ["cleo", r"Data\Maps"]
        {
            let selector = ProfileRootSelector {
                profile_name: "default",
                mod_id: "m",
                source,
            };
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false))
                .expect("disable the root");
        }
        let entry = load_profile_for_edit(&root, "default").expect("read profile").mods[0].clone();
        let roots = crate::planning::effective_install_roots(
            &read_mod_config_json(&config).expect("read config").install_roots,
            &entry.root_overrides,
        );
        assert!(roots.is_empty(), "both roots are disabled: {:?}", roots.iter().map(|root| &root.source).collect::<Vec<_>>());

        let selector = ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source: "Textures",
        };
        assert!(
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false)).is_err(),
            "a root the mod does not have is refused"
        );
        remove_test_profile(&root);
    }

    #[test]
    fn listing_ignores_legacy_profile_headers()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-listing-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(profiles.join("a.json"), "{}").expect("write fixture");
        fs::write(profiles.join("a.profile"), "version=1").expect("write fixture");
        fs::write(profiles.join("b.profile"), "version=1").expect("write fixture");

        let (found, legacy) = profile_files(&profiles).expect("list");
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("a.json"));
        assert_eq!(legacy, SAMPLE_LEGACY_COUNT, "both legacy headers are counted as ignored");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
