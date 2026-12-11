
    fn session_record(
        game_root: &Path,
        session_id: &str,
        live: &Path,
        state: &str,
    ) -> SaveSession
    {
        return SaveSession {
            version: 1,
            session_id: session_id.to_string(),
            state: state.to_string(),
            save_set: "main".to_string(),
            revision: "r".to_string(),
            profile: "p".to_string(),
            game: SessionGame {
                root: game_root.display().to_string(),
                ..Default::default()
            },
            revisions: SessionRevisions::default(),
            adapter: None,
            backend: "test".to_string(),
            roots: vec![SaveSessionRoot {
                label: "saves".to_string(),
                path: live.display().to_string(),
                pre_files: Vec::new(),
                pre_bytes: 0,
            }],
            started_unix: unix_now(),
            updated_unix: unix_now(),
            cloud_sync: false,
            external_changes: Vec::new(),
            result_diff: None,
            pending_capture_id: None,
            notes: Vec::new(),
        };
    }
