
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the adopted profile under judgment is what these name.
    const SAMPLE_TWO: usize = 2;
    const SAMPLE_THREE: usize = 3;

    #[test]
    fn mods_folder_matches_imported_mod_by_id()
    {
        let mut known = BTreeMap::new();
        known.insert("mytexturemod".to_string(), "MyTextureMod".to_string());
        assert_eq!(
            matched_manager_mod("MyTextureMod", &known).as_deref(),
            Some("MyTextureMod")
        );
        assert!(matched_manager_mod("OtherMod", &known).is_none());
    }

    #[test]
    fn nothing_is_adopted_while_a_run_is_still_applied()
    {
        // Adopt registers what it finds in the game folder as the user's own
        // installed mods. A run not cleaned up yet has its files there too
        // (GTA IV plugins and scripts are adopted file by file), so they were
        // adopted as live mods, and the run's cleanup then deleted them from
        // under their new configs.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-applied-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("plugins")).fixture("create plugins");
        fs::write(game_root.join("GTAIV.exe"), b"exe").fixture("write exe");
        fs::write(game_root.join("plugins").join("Deployed.asi"), b"asi").fixture("a run's file");
        ensure_state(&game_root).fixture("state");
        let journal = state_directory(&game_root).join("journals").join("run-default-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals")).fixture("create journals");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&game_root, "prepared", "default", &journal).fixture("record prepare");

        let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting);

        assert!(refused.is_err(), "nothing is adopted over an applied run");
        assert!(
            !state_directory(&game_root).join("profiles").join("adopted.json").exists(),
            "no profile was written"
        );
        crate::planning::record_deploy_event(&game_root, "rolled-back", "", &journal).fixture("record cleanup");
        apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
            .fixture("adopt once the run is cleaned up");
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }

    #[test]
    fn gta_iv_adopt_targets_live_folders_without_a_modloader_path()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("plugins")).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("plugins").join("Mod.asi"), b"asi")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("scripts")).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("scripts").join("My.net.dll"), b"dll")
            .fixture("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");

        apply_adopt(&game_root, "adopted-iv", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt applies");

        let profile = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("adopted-iv.json"),
        )
        .fixture("profile was written");
        let mut targets: Vec<String> = Vec::new();
        for entry in &profile.mods
        {
            let config = read_mod_config_json(&entry.config).fixture("mod config was written");
            assert_eq!(config.shape.as_deref(), Some("mixed"));
            for root in &config.install_roots
            {
                // GTA IV has no modloader folder; adopted roots point at the
                // live plugins/, scripts/ (or update/) folders.
                assert_ne!(root.kind, "modloader");
                targets.push(root.target.clone());
            }
        }
        targets.sort();
        assert_eq!(targets, vec!["plugins".to_string(), "scripts".to_string()]);
        fs::remove_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn adopts_modloader_folders_without_copying()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("modloader").join("KnownMod"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("modloader").join("UnknownMod"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("modloader").join("KnownMod").join("a.dff"), b"a")
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("modloader").join("UnknownMod").join("b.dff"), b"b")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join(".sa-mod-manager").join("mods").join("known"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(
            game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join("known")
                .join("mod.json"),
            r#"{"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
        )
        .fixture("the test fixture is created before this assertion reads it");

        let report = collect_adopt_report(&game_root).fixture("adopt the fixture");
        let known = report
            .candidates
            .iter()
            .find(|candidate| candidate.folder == "KnownMod")
            .fixture("KnownMod is listed");
        assert_eq!(known.matched_mod.as_deref(), Some("known"));
        assert!(known.confidence > CONFIDENCE_EXACT_ID);
        let unknown = report
            .candidates
            .iter()
            .find(|candidate| candidate.folder == "UnknownMod")
            .fixture("UnknownMod is listed");
        assert!(unknown.matched_mod.is_none());
        assert!(!game_root.join("library").exists(), "adopt must not copy");
        fs::remove_dir_all(&game_root).fixture("remove the test fixture");
    }


    #[test]
    fn apply_creates_a_profile_without_copying_files()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-apply-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in apply_creates_a_profile_without_copying_files_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder))
                .fixture("create fixture");
            fs::write(
                game_root.join("modloader").join(folder).join("file.dff"),
                b"x",
            )
            .fixture("write fixture");
        }
        let known_dir = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("known");
        fs::create_dir_all(&known_dir).fixture("create fixture");
        fs::write(
            known_dir.join("mod.json"),
            r#"{"version":1,"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
        assert_eq!(result.matched, 1);
        assert_eq!(result.local, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read adopted profile");
        assert_eq!(profile.mods.len(), SAMPLE_TWO);
        assert!(!game_root.join(".sa-mod-manager").join("library").exists());
        assert!(game_root
            .join(".sa-mod-manager")
            .join("local-packages")
            .join("local_unknownmod")
            .join("manifest.json")
            .is_file());

        // An existing profile is only reused with merge, and merge is idempotent.
        let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
            .expect_err("existing profile is refused without merge");
        assert!(refused.to_string().contains("--merge"));

        fs::create_dir_all(game_root.join("modloader").join("LaterMod"))
            .fixture("create fixture");
        fs::write(
            game_root
                .join("modloader")
                .join("LaterMod")
                .join("file.dff"),
            b"x",
        )
        .fixture("write fixture");
        let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");
        assert_eq!(merged.skipped_existing, SAMPLE_TWO);
        assert_eq!(merged.local, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read merged profile");
        assert_eq!(profile.mods.len(), SAMPLE_THREE);

        let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
        assert_eq!(again.local, 0);
        assert_eq!(again.matched, 0);
        assert_eq!(again.skipped_existing, SAMPLE_THREE);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }



    /// Cases for `apply_creates_a_profile_without_copying_files`, declared apart from the logic that reads them.
    fn apply_creates_a_profile_without_copying_files_cases() -> Vec<&'static str>
    {
        return vec!["KnownMod", "UnknownMod"];
    }


    #[test]
    fn a_folder_name_never_claims_another_mods_identity()
    {
        // `SkyGfx_Extra` is not the skygfx mod, and `Car` is not
        // cartoon_shader, but a bare prefix matched both: a fresh adopt wrote
        // skygfx into the profile twice, and a merge retargeted the profile's
        // skygfx at `modloader/SkyGfx_HD`, so the next run copied skygfx over
        // an unrelated mod's files.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-loose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in a_folder_name_never_claims_another_mods_identity_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
            fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
                .fixture("write fixture");
        }
        for (id, target) in a_folder_name_never_claims_another_mods_identity_cases_2()
        {
            let config_dir = state_directory(&game_root).join("mods").join(id);
            fs::create_dir_all(&config_dir).fixture("create fixture");
            fs::write(
                config_dir.join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"{id}","install_roots":[{{"source":".","target":"{target}","kind":"modloader","enabled":true,"optional":false}}]}}"#
                ),
            )
            .fixture("write fixture");
        }
        let profile_path = state_directory(&game_root).join("profiles").join("adopted.json");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        assert_eq!(result.matched, 1);
        assert_eq!(result.local, SAMPLE_TWO);
        let profile = read_profile_json(&profile_path).fixture("read profile");
        let mut ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec!["local_car", "local_skygfx_extra", "skygfx"]);

        fs::create_dir_all(game_root.join("modloader").join("SkyGfx_HD")).fixture("create fixture");
        fs::write(game_root.join("modloader").join("SkyGfx_HD").join("file.dff"), b"x")
            .fixture("write fixture");
        let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");

        assert_eq!(merged.local, 1);
        let profile = read_profile_json(&profile_path).fixture("read profile");
        let skygfx = profile
            .mods
            .iter()
            .find(|entry| entry.id == "skygfx")
            .fixture("skygfx stays in the profile");
        assert!(skygfx.root_overrides.is_empty(), "{:?}", skygfx.root_overrides);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }



    /// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
    fn a_folder_name_never_claims_another_mods_identity_cases() -> Vec<&'static str>
    {
        return vec!["SkyGfx", "SkyGfx_Extra", "Car"];
    }

    /// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
    fn a_folder_name_never_claims_another_mods_identity_cases_2() -> Vec<(&'static str, &'static str)>
    {
        return vec![("skygfx", "modloader/SkyGfx"), ("cartoon_shader", ".")];
    }

    #[test]
    fn a_mod_owning_two_live_folders_is_adopted_once()
    {
        // Both folders are the pack's own targets, so each matched it, and the
        // profile received the pack twice: one run deployed it twice over and
        // enabling or disabling it reached only the first entry.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-two-folders-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in a_mod_owning_two_live_folders_is_adopted_once_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
            fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
                .fixture("write fixture");
        }
        let config_dir = state_directory(&game_root).join("mods").join("pack");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            r#"{"version":1,"id":"pack","package":"pack","install_roots":[{"source":"cars","target":"modloader/PackCars","kind":"modloader","enabled":true,"optional":false},{"source":"skins","target":"modloader/PackSkins","kind":"modloader","enabled":true,"optional":false}]}"#,
        )
        .fixture("write fixture");

        apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("adopted.json"),
        )
        .fixture("read profile");
        let ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["pack"]);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }


    /// Cases for `a_mod_owning_two_live_folders_is_adopted_once`, declared apart from the logic that reads them.
    fn a_mod_owning_two_live_folders_is_adopted_once_cases() -> Vec<&'static str>
    {
        return vec!["PackCars", "PackSkins"];
    }
    #[test]
    fn a_matched_saints_row_mod_is_pointed_at_its_live_mods_folder()
    {
        // A Saints Row candidate is `Mods/<name>`, already game-relative. The
        // identity override prefixed it with `modloader/`, so the matched mod
        // was retargeted into `modloader/Mods/MyMod`, a folder no Saints Row
        // game reads, and the next run copied the mod there.
        let game_root = saints_row_fixture("sr2-matched", "SR2_pc.exe");
        let config_dir = state_directory(&game_root).join("mods").join("mymod");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            r#"{"version":1,"id":"mymod","package":"mymod","install_roots":[{"source":"payload","target":".","kind":"direct_managed","enabled":true,"optional":false}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        assert_eq!(result.matched, 1);
        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("adopted.json"),
        )
        .fixture("read profile");
        let entry = profile
            .mods
            .iter()
            .find(|entry| entry.id == "mymod")
            .fixture("the matched mod is in the profile");
        assert_eq!(
            entry
                .root_overrides
                .get("payload")
                .and_then(|root_override| root_override.target.as_deref()),
            Some("Mods/MyMod")
        );
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }


    #[test]
    fn an_adopted_saints_row_the_third_folder_stays_where_it_lies()
    {
        // SR3 and Remastered adopt the same `Mods/<name>` folders as SR2, but
        // only SR2 counted as an identity adapter, so their local packages
        // targeted `modloader/Mods/<name>` and a run copied the live folder
        // into a tree the game never reads instead of leaving it in place.
        for (label, executable) in an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases()
        {
            let game_root = saints_row_fixture(label, executable);

            let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

            assert_eq!(result.local, 1, "{executable}");
            let profile = read_profile_json(
                &state_directory(&game_root).join("profiles").join("adopted.json"),
            )
            .fixture("read profile");
            let config =
                read_mod_config_json(&profile.mods[0].config).fixture("read local package");
            assert_eq!(config.install_roots[0].target, "Mods/MyMod", "{executable}");
            assert_ne!(config.install_roots[0].kind, "modloader", "{executable}");
            fs::remove_dir_all(&game_root).fixture("remove fixture");
        }
    }


    /// Cases for `an_adopted_saints_row_the_third_folder_stays_where_it_lies`, declared apart from the logic that reads them.
    fn an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("sr3", "SaintsRowTheThird.exe"), ("sr3r", "SRTTR.exe")];
    }
    #[test]
    fn a_matched_live_folder_becomes_a_profile_identity_root()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let live = game_root.join("modloader").join("Weapons Pack");
        fs::create_dir_all(&live).fixture("create fixture");
        fs::write(live.join("file.dff"), b"x").fixture("write fixture");
        let weapons_dir = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("weapons_pack");
        fs::create_dir_all(&weapons_dir).fixture("create fixture");
        fs::write(
            weapons_dir.join("mod.json"),
            r#"{"version":1,"id":"weapons_pack","package":"weapons_pack","install_roots":[{"source":"To the GTA root folder","target":".","kind":"direct"}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
        assert_eq!(result.matched, 1);
        assert_eq!(result.identity_roots, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read adopted profile");
        let entry = profile
            .mods
            .iter()
            .find(|entry| entry.id == "weapons_pack")
            .fixture("matched mod is in the profile");
        let root_override = entry
            .root_overrides
            .get("To the GTA root folder")
            .fixture("the root is overridden");
        assert_eq!(
            root_override.target.as_deref(),
            Some("modloader/Weapons Pack")
        );
        // The mod's own config is untouched: the override is per profile.
        let config = read_mod_config_json(&weapons_dir.join("mod.json"))
            .fixture("read mod config");
        assert_eq!(config.install_roots[0].target, ".");

        let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
        assert_eq!(again.identity_roots, 0, "re-applying is idempotent");
        assert_eq!(again.skipped_existing, 1);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }

    fn saints_row_fixture(label: &str, executable: &str) -> PathBuf
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-{label}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("Mods").join("MyMod")).fixture("create fixture");
        fs::write(game_root.join(executable), b"exe").fixture("write fixture");
        fs::write(game_root.join("Mods").join("MyMod").join("x.xtbl"), b"x")
            .fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        return game_root;
    }
}
