
    #[test]
    fn builds_a_separate_root_and_leaves_the_base_alone()
    {
        let root = fixture();
        let base_before = sha256_file(&root.join("data").join("base.dat")).expect("hash base");
        let report = build_environment(&root, "p").expect("build");
        // Two payload files plus the activated modloader.ini.
        assert_eq!(report.stats.overlay_files, SAMPLE_OVERLAY_COUNT);
        let env = environment_root(&root, "p");
        assert_eq!(
            fs::read_to_string(env.join("data").join("mod.dat")).expect("read overlay"),
            "modded"
        );
        assert_eq!(
            fs::read_to_string(env.join("data").join("new.dat")).expect("read overlay"),
            "new"
        );
        assert_eq!(
            fs::read_to_string(env.join("data").join("base.dat")).expect("read base"),
            "base"
        );
        assert_eq!(
            sha256_file(&root.join("data").join("base.dat")).expect("hash base"),
            base_before
        );
        let ini = fs::read_to_string(env.join("modloader").join("modloader.ini"))
            .expect("read environment ini");
        assert!(ini.contains("Profile = SAMM_p"), "{ini}");
        assert!(ini.contains("[Profiles.SAMM_p.Config]"), "{ini}");
        assert_eq!(
            report.stats.base.linked, 0,
            "the default build is isolated: no base file is hardlinked"
        );
        let verify = verify_environment(&root, "p").expect("verify");
        assert!(verify.ok, "{verify:?}");
        assert_eq!(verify.recipe_sha256, report.recipe_sha256);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
