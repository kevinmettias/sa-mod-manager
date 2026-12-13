

    #[test]
    fn recovery_handles_every_durable_session_state()
    {
        for (state, expect_capture) in recovery_handles_every_durable_session_state_cases()
        {
            let SessionFixture { root, live } = fixture();
            make_set(&root, &live);
            let roots = [SaveRootSource {
                label: "saves",
                path: &live,
            }];
            let session = begin_save_session(BeginSaveSession {
                game_root: &root,
                save_set: "main",
                revision: None,
                profile: "p",
                adapter: Some("gta-sa"),
                backend: "environment",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            })
            .fixture("begin");
            fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
            let mut record = read_session(&root, &session.session_id).fixture("read");
            record.state = state.to_string();
            if matches!(state, "captured" | "restoring" | "restore-failed")
            {
                // These states follow a completed capture; record one so the
                // journal matches what the interruption would have left.
                let captured = capture_save_set_with_options(CaptureRequest {
                    game_root: &root,
                    name: "main",
                    roots: &roots,
                    reason: "managed session end",
                    source: "session",
                    make_active: true,
                    options: CaptureOptions {
                        parent_override: Some(&session.revision),
                        revision_id: None,
                    },
                })
                .fixture("capture");
                record.revisions.result = Some(captured.id);
            }
            write_session(&root, &record).fixture("write state");
            let reports = recover_save_sessions(&root).fixture("recover");
            assert_eq!(reports.len(), 1, "{state}");
            assert!(reports[0].live_restored, "{state}");
            assert_eq!(
                fs::read(live.join("GTASAsf1.b")).fixture("read"),
                b"pre",
                "{state}"
            );
            let index = read_save_set_index(&root, "main").fixture("index");
            let recovered = index
                .revisions
                .iter()
                .filter(|revision| revision.source == "recovered")
                .count();
            assert_eq!(recovered, usize::from(expect_capture), "{state}");
            assert!(active_session(&root).is_none(), "{state} is finalized");
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }


    /// Cases for `recovery_handles_every_durable_session_state`, declared apart from the logic that reads them.
    fn recovery_handles_every_durable_session_state_cases() -> Vec<(&'static str, bool)>
    {
        return vec![ ("prepared", false), ("materialized", true), ("captured", false), ("restoring", false), ("restore-failed", false),];
    }