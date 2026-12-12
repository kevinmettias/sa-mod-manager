    #[test]
    fn an_add_on_does_not_stand_in_for_the_mod_it_extends()
    {
        // A declared dependency was matched as a fragment of every mod's
        // ids and names, so `sodium` was satisfied by `sodium-extra`, an
        // add-on that declares its own id and needs Sodium itself: the
        // missing dependency went unreported and the game would not start.
        let root = fixture_root();
        write_mod(&root, "app", "app", ModLinks { depends: &["sodium"], breaks: &[] });
        write_mod(&root, "extra", "sodium-extra", ModLinks { depends: &["sodium"], breaks: &[] });
        write_profile_row(&root, "app", ProfileRowState::Enabled);
        write_profile_row(&root, "extra", ProfileRowState::Enabled);

        let requirements = collect_declared_requirements(&root, "test").fixture("collect");

        let of_app = requirements
            .iter()
            .find(|requirement| requirement.dependent == "app" && requirement.dependency == "sodium")
            .fixture("the app's requirement");
        assert_eq!(of_app.status, DECLARED_STATUS_MISSING, "the add-on is not Sodium");

        // Sodium itself, imported under a library id of its own, provides it.
        write_mod(&root, "sodium_fabric_0_5", "sodium", ModLinks { depends: &[], breaks: &[] });
        write_profile_row(&root, "sodium_fabric_0_5", ProfileRowState::Disabled);
        let requirements = collect_declared_requirements(&root, "test").fixture("collect");
        let of_app = requirements
            .iter()
            .find(|requirement| requirement.dependent == "app" && requirement.dependency == "sodium")
            .fixture("the app's requirement");
        assert_eq!(of_app.status, DECLARED_STATUS_AVAILABLE);
        assert_eq!(of_app.provider.as_deref(), Some("sodium_fabric_0_5"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
