
    #[test]
    fn managed_profile_preserves_user_config_and_leaves_default_active()
    {
        let existing = "\
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
UserMod = 70
";
        let mut priorities = BTreeMap::new();
        priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");

        // The user's own profile, active profile, and priorities are untouched.
        assert!(ini.contains("Profile = Default"));
        assert!(ini.contains("UserMod = 70"));
        // Our managed profile is added, inheriting the user's Default.
        assert!(ini.contains("[Profiles.SAMM_default.Config]"));
        assert!(ini.contains("Parents = Default"));
        assert!(ini.contains("[Profiles.SAMM_default.Priority]"));
        assert!(ini.contains("my_mod = 100"));
    }

    #[test]
    fn managed_profile_returns_none_when_already_current()
    {
        let existing = "\
[Profiles.SAMM_default.Config]
Parents = Default

[Profiles.SAMM_default.Priority]
my_mod = 100
";
        let mut priorities = BTreeMap::new();
        priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
        assert!(
            render_modloader_managed_profile(ModLoaderManagedProfileRender {
                existing: Some(existing),
                profile: "SAMM_default",
                parent: "Default",
                limit: MODLOADER_TEST_LIMIT,
                folder_priorities: &priorities,
                ignore_folders: &[],
                ignore_files: &[],
            })
            .is_none()
        );
    }

    #[test]
    fn modloader_log_scrapes_version_errors_and_warnings()
    {
        let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/late_mod\"
Warning: ignoring file \"readme.txt\"
Failed to read \"modloader/broken/veh.dff\"
Everything loaded fine
Could not open archive gta3.img
";
        let summary = parse_modloader_log(log);
        assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(
            summary.errors.len(),
            EXPECTED_LOG_ERROR_COUNT,
            "errors: {:?}",
            summary.errors
        );
        assert!(summary.errors.iter().any(|l| l.contains("Failed to read")));
        assert!(summary.errors.iter().any(|l| l.contains("Could not open")));
        assert_eq!(summary.warnings.len(), 1);
        assert!(summary.warnings[0].contains("ignoring"));
        assert!(!summary.is_clean());
    }

    #[test]
    fn a_code_page_modloader_log_is_still_read()
    {
        // ModLoader writes its log in the system code page, naming each mod
        // folder it loads. One Cyrillic folder name made the whole log invalid
        // UTF-8; read only as UTF-8 it read as absent, and doctor and the UI
        // showed none of the errors it recorded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modloader-log-code-page-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let modloader = root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut log: Vec<u8> = b"Using data from \"modloader/".to_vec();
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        log.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
        log.extend(b"\"\r\nFailed to read \"modloader/broken/veh.dff\"\r\n");
        fs::write(modloader.join("modloader.log"), &log).fixture("write fixture");

        let summary = read_modloader_log(&root).fixture("the log is read");

        assert!(
            summary.errors.iter().any(|line| line.contains("Failed to read")),
            "the recorded error is reported: {:?}",
            summary.errors
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn modloader_log_clean_run_has_no_findings()
    {
        let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/a\"
Using data from \"modloader/b\"
";
        let summary = parse_modloader_log(log);
        assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(summary.is_clean());
        assert!(!summary.truncated);
    }

    #[test]
    fn activating_a_profile_joins_an_existing_folder_config_section()
    {
        // A `[Folder.Config]` section without a `Profile` line (other settings
        // only) got a second `[Folder.Config]` section appended at the end of
        // modloader.ini for the profile, leaving ModLoader two sections of one
        // name to choose between.
        let ini = "[Folder.Config]
PriorityLimit = 100

[Profiles.Default.Priority]
A = 1
";
        let activated = set_folder_config_profile(ini, "SAMM_p");
        assert_eq!(activated.matches("[Folder.Config]").count(), 1, "{activated}");
        assert_eq!(
            activated,
            "[Folder.Config]
PriorityLimit = 100
Profile = SAMM_p

[Profiles.Default.Priority]
A = 1
"
        );
        assert_eq!(set_folder_config_profile(&activated, "SAMM_p"), activated, "activating again changes nothing");
        // With no such section, one is still added.
        let added = set_folder_config_profile("[Profiles.Default.Priority]
A = 1
", "SAMM_p");
        assert!(added.ends_with("[Folder.Config]
Profile = SAMM_p
"), "{added}");
    }

    #[test]
    fn a_managed_profile_never_inherits_another_managed_profile()
    {
        // ModLoader unions a parent's IgnoreMods into its child. Rendered
        // with `SAMM_pa` left active (an `--activate` run cleaned up with
        // `--keep-ini`), `SAMM_pb` inherited pa's ignore list, so every mod
        // pa disabled was ignored under pb, even one pb enables.
        assert_eq!(super::modloader_managed_parent("SAMM_pa"), "Default");
        assert_eq!(super::modloader_managed_parent("samm_pb"), "Default");
        assert_eq!(super::modloader_managed_parent("MyProfile"), "MyProfile");
        // A Parents line an earlier render wrote is corrected, not kept.
        let existing = "[Profiles.SAMM_pb.Config]\nParents = SAMM_pa\n\n[Folder.Config]\nProfile = SAMM_pa\n";
        let rendered = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: "SAMM_pb",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &BTreeMap::new(),
            ignore_folders: &[],
            ignore_files: &[],
        })
        .fixture("the stale parent is rewritten");
        assert!(rendered.contains("[Profiles.SAMM_pb.Config]\nParents = Default\n"), "{rendered}");
        assert!(!rendered.contains("Parents = SAMM_pa"), "{rendered}");
    }
