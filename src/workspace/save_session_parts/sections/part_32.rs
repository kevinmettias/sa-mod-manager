
    #[test]
    fn nested_save_roots_are_refused_within_one_session()
    {
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-overlap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let parent = base.join("saves");
        let child = parent.join("episodes");
        fs::create_dir_all(&child).fixture("roots");
        let lock_dir = base.join("locks");
        let roots = [
            SaveRootSource {
                label: "saves",
                path: &parent,
            },
            SaveRootSource {
                label: "episodes",
                path: &child,
            },
        ];
        let error = SaveRootLocks::acquire(&lock_dir, &base.join("game"), "s1", &roots)
            .expect_err("nested roots must be refused");
        assert!(format!("{error}").contains("overlap"));
        fs::remove_dir_all(&base).fixture("remove fixture");
    }
