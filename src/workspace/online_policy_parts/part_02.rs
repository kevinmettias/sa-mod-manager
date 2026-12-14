#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{ProfileJson, create_baseline, unix_now};
    use std::env;
    use std::fs;

    #[test]
    fn online_policy_round_trips_and_clears()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "skip_files".to_string(),
            serde_json::json!(["keep.me"]),
        );
        write_profile_json(&root, &profile).fixture("write fixture");

        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::Unspecified
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::SinglePlayer)
            .fixture("set single-player");
        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::SinglePlayer
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::Unspecified).fixture("clear");
        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::Unspecified
        );
        let reloaded =
            read_profile_json(&state.join("profiles").join("p.json")).fixture("read profile");
        assert!(
            reloaded.extra.contains_key("skip_files"),
            "setting the policy must not disturb other profile extras"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn online_launch_with_mods_requires_acknowledgement()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-ack-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"m","enabled":true,"load_order":0,"config":"x"}]}"#,
        )
        .fixture("write profile");
        let error = online_launch_gate(&root, "p", OnlinePolicy::Online)
            .expect_err("mods online require acknowledgement");
        assert!(format!("{error}").contains("acknowledge"));
        set_profile_online_risk_acknowledged(&root, "p", ProfileModActivation::Enabled).fixture("acknowledge");
        assert!(
            online_launch_gate(&root, "p", OnlinePolicy::Online)
                .fixture("acknowledged")
                .is_empty(),
            "an acknowledged risk adds no arguments"
        );
        // A profile with no enabled mods is still not verified-clean until a
        // baseline exists: the environment could carry bootstrap loaders or
        // deployed files the profile does not account for.
        fs::write(
            state.join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write clean profile");
        let error = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .expect_err("no baseline means no verified-clean claim");
        assert!(format!("{error}").contains("unknown"));
        fs::create_dir_all(root.join("data")).fixture("create game data");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        create_baseline(&root).fixture("create baseline");
        assert_eq!(
            profile_online_readiness(&root, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean
        );
        assert!(online_launch_gate(&root, "q", OnlinePolicy::Online)
            .fixture("verified-clean online")
            .is_empty(), "a verified-clean game adds no arguments");
        // Any drift invalidates the verified-clean claim.
        fs::write(root.join("data").join("handling.cfg"), b"modded").fixture("modify data");
        let error = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .expect_err("drift invalidates verified-clean");
        assert!(format!("{error}").contains("unknown"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn single_player_refuses_when_no_offline_launch_is_verified()
    {
        let error =
            resolve_offline_arguments("p", GameAdapterId::GtaIv, OnlineServices::Present, &[])
                .expect_err("an unverified offline launch is refused");
        let message = error.to_string();
        assert!(message.contains("single-player"), "{message}");
        assert!(message.contains("refusing"), "{message}");
    }

    #[test]
    fn single_player_uses_the_verified_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaV, OnlineServices::Present, &["-scofflineonly"])
                .fixture("verified offline arguments");
        assert_eq!(arguments, vec!["-scofflineonly".to_string()]);
    }

    #[test]
    fn games_without_online_services_need_no_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaSa, OnlineServices::Absent, &[]).fixture("allowed");
        assert!(arguments.is_empty(), "{arguments:?}");
    }

    #[test]
    fn a_permanent_install_still_in_place_is_not_a_clean_online_game()
    {
        // The baseline tracks the executable and data files, not what a mod
        // adds beside them. A permanent install that put a script loader's
        // `.asi` in the game folder left the baseline clean, so an online
        // profile with no mods was declared verified-clean and launched
        // online without asking.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-permanent-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(game.join("data")).fixture("create game");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(game.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        let package = root.join("Trainer");
        fs::create_dir_all(&package).fixture("create package");
        fs::write(package.join("trainer.asi"), b"asi").fixture("write asi");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("permanent install");
        create_baseline(&game).fixture("baseline after the install");
        fs::write(
            state_directory(&game).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        assert_ne!(
            profile_online_readiness(&game, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean,
            "the installed mod is still in the game folder"
        );
        let refusal = online_launch_gate(&game, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("rollback"), "an online launch asks first and names the install: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_loader_copied_in_by_hand_is_not_a_clean_online_game()
    {
        // The most common modded setup was put in place before the manager:
        // an ASI loader and a menu `.asi` copied into the game folder by hand.
        // Neither is a file the baseline tracks and neither was installed by
        // the manager, so an online profile with no mods was declared
        // verified-clean and launched online with them loaded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-hand-loader-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        for file in ["dinput8.dll", "menu.asi"]
        {
            fs::write(root.join(file), b"hand-installed").fixture("copy in a mod by hand");
        }
        create_baseline(&root).fixture("baseline");
        fs::write(
            state_directory(&root).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        assert_ne!(
            profile_online_readiness(&root, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean,
            "a script loader is in the game folder"
        );
        let refusal = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("menu.asi"), "the refusal names what loads: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_in_the_loader_search_folders_is_not_a_clean_online_game()
    {
        // The Ultimate ASI Loader loads plugins from scripts/ and plugins/ as
        // well as the game folder, and can be named dxgi.dll, which the loader
        // list does not hold. A menu there, with such a loader, left an online
        // profile verified-clean.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-plugins-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::create_dir_all(root.join("plugins")).fixture("create plugins");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        fs::write(root.join("dxgi.dll"), b"loader").fixture("copy in a loader");
        fs::write(root.join("plugins").join("menu.asi"), b"menu").fixture("copy in a menu");
        create_baseline(&root).fixture("baseline");
        fs::write(
            state_directory(&root).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        let refusal = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("plugins/menu.asi"), "the refusal names the plugin: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
