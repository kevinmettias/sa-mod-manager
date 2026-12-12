
    #[test]
    fn a_cloud_path_requires_explicit_consent()
    {
        let SessionFixture { root, live: _live } = fixture();
        let cloud = root.join("OneDrive").join("saves");
        fs::create_dir_all(&cloud).fixture("create cloud");
        fs::write(cloud.join("GTASAsf1.b"), b"cloud").fixture("write");
        let roots = [SaveRootSource {
            label: "saves",
            path: &cloud,
        }];
        create_save_set(&root, "cloud", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "cloud",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: false,
        })
        .expect_err("cloud");
        assert!(format!("{error}").contains("cloud-synced"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
