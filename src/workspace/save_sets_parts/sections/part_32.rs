

    #[test]
    fn profiles_share_a_set_and_can_bind_another()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("main");
        create_save_set(&root, "alt", None, NewSaveSetSource::Live(&roots)).fixture("alt");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        for name in profiles_share_a_set_and_can_bind_another_cases()
        {
            fs::write(
                profiles.join(format!("{name}.json")),
                format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
            )
            .fixture("write profile");
        }
        set_profile_save_set(&root, "p1", Some("main")).fixture("bind p1");
        set_profile_save_set(&root, "p2", Some("main")).fixture("bind p2");
        let p1 = read_profile_json(&profiles.join("p1.json")).fixture("read p1");
        let p2 = read_profile_json(&profiles.join("p2.json")).fixture("read p2");
        assert_eq!(profile_save_set(&p1).as_deref(), Some("main"));
        assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
        // One profile can switch sets without affecting the other.
        set_profile_save_set(&root, "p1", Some("alt")).fixture("rebind");
        let p1 = read_profile_json(&profiles.join("p1.json")).fixture("read p1");
        let p2 = read_profile_json(&profiles.join("p2.json")).fixture("read p2");
        assert_eq!(profile_save_set(&p1).as_deref(), Some("alt"));
        assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `profiles_share_a_set_and_can_bind_another`, declared apart from the logic that reads them.
    fn profiles_share_a_set_and_can_bind_another_cases() -> Vec<&'static str>
    {
        return vec!["p1", "p2"];
    }