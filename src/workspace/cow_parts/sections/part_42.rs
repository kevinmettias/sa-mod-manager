
    #[test]
    fn an_adopted_modloader_folder_is_part_of_the_environment()
    {
        // An adopted mod is deployed in place: its files under modloader/
        // are its source, so the run plan does not copy them. The base walk
        // left out every modloader/<folder> the profile did not place, so the
        // environment launched without the adopted mod and still verified.
        let root = fixture();
        fs::create_dir_all(root.join("modloader").join("Adopted")).expect("create live mod");
        fs::write(root.join("modloader").join("Adopted").join("x.dff"), b"adopted")
            .expect("write live mod");
        crate::workspace::adopt::apply_adopt(&root, "p", Activation::LeaveInactive, ProfileMerge::Merge).expect("adopt");

        build_environment(&root, "p").expect("build");

        assert_eq!(
            fs::read(environment_root(&root, "p").join("modloader").join("Adopted").join("x.dff"))
                .expect("the adopted mod is in the environment"),
            b"adopted"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
