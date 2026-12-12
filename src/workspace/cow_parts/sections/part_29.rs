
    #[test]
    fn verify_uses_the_winning_overlay_and_retires_shadowed_base_entries()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let mut manifest = read_manifest(&root, "p")
            .fixture("read manifest")
            .fixture("manifest");
        let winner = manifest
            .overlay
            .iter()
            .find(|entry| entry.path == "data/mod.dat")
            .fixture("winner entry")
            .clone();
        let mut loser = winner.clone();
        loser.sha256 = Some("sha256:deadbeef".to_string());
        loser.mod_id = Some("lost-provider".to_string());
        // Record the losing provider ahead of the winner, as build order does.
        manifest.overlay.insert(0, loser);
        // A base file with the same target was replaced by the overlay; its
        // original identity must not be verified against the winner either.
        manifest.base.push(CowEntry {
            path: "data/mod.dat".to_string(),
            kind: "copy".to_string(),
            bytes: 1,
            modified_unix: 1,
            nlink: None,
            sha256: Some("sha256:deadbeef".to_string()),
            mod_id: None,
        });
            let manifest_path_value_3 = manifest_path(&root, "p");
        fs::write(
            manifest_path_value_3,
            serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
        )
        .fixture("write manifest");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(verify.ok, "changed: {:?}", verify.changed);
        assert!(verify.changed.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
