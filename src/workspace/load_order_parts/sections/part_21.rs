
    #[test]
    fn applying_the_load_order_keeps_disabled_mods_in_their_slots()
    {
        // The solver orders enabled mods only. Applying its order must not
        // move every disabled mod to the end: re-enabling `z` would then load
        // it after `b`, so `z`'s copies would beat `b`'s, and `z` and `c`
        // would swap.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-apply-disabled-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).expect("create fixture state");
        let profile = ProfileJson {
            name: "keep".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, 0),
                export_entry("z", ProfileModActivation::Disabled, 1),
                export_entry("b", ProfileModActivation::Enabled, SAMPLE_TWO),
                export_entry("c", ProfileModActivation::Disabled, SAMPLE_THREE),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).expect("write fixture profile");

        apply_load_order(&root, "keep").expect("apply the load order");

        let mut mods = load_profile_for_edit(&root, "keep").expect("read profile").mods;
        mods.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        let ids: Vec<&str> = mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "z", "b", "c"]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
