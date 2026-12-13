
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the runtime capture under judgment is what these name.
    const FIRST_MONEY: i32 = 11_000;
    const FIRST_MISSIONS: u32 = 5;
    const SECOND_MONEY: i32 = 9_000;
    const SECOND_MISSIONS: u32 = 3;
    const THIRD_MONEY: i32 = 9_500;
    const THIRD_MISSIONS: u32 = 4;

    #[test]
    fn refuses_a_stale_or_incapable_bridge()
    {
        let root = fixture();
        let missing = runtime_bridge_status(&root, Some("p"));
        assert!(!missing.present && !missing.active);
        write_bridge(&root, unix_now(), &["telemetry"]);
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.valid && status.alive && !status.stale);
        assert!(!status.active);
        assert!(
            status
                .notes
                .iter()
                .any(|note| note.contains("save-capture")),
            "{:?}",
            status.notes
        );
        assert!(
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "test",
            make_active: false,
        }).is_err()
        );

        write_bridge(
            &root,
            unix_now().saturating_sub(BRIDGE_STALE_SECS + 1),
            &["save-capture"],
        );
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.stale && !status.active);
        assert!(
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "test",
            make_active: false,
        }).is_err()
        );

        // Unknown process identity fails closed even with a fresh heartbeat.
        let manifest = serde_json::json!({
            "version": 1,
            "adapter": "gta-sa",
            "pid": std::process::id(),
            "started_unix": unix_now(),
            "heartbeat_unix": unix_now(),
            "capabilities": ["save-capture"],
            "profile": "p",
        });
        fs::write(
            bridge_path(&root),
            serde_json::to_string_pretty(&manifest).fixture("manifest"),
        )
        .fixture("write bridge");
        let status = runtime_bridge_status(&root, Some("p"));
        assert!(status.alive && !status.active);
        assert!(
            status
                .notes
                .iter()
                .any(|note| note.contains("creation time")),
            "{:?}",
            status.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_cooperative_hook_serves_a_capture_request()
    {
        let root = fixture();
        write_bridge(&root, unix_now(), &["save-capture"]);
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_4 =
            super::super::save_inspect::sample_save_bytes(FIRST_MONEY, FIRST_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_4,
        )
        .fixture("save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("set");
        let request = request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "hook test",
            make_active: false,
        })
            .fixture("request");
        run_runtime_hook(RuntimeHookConfig {
            game_root: root.clone(),
            adapter: "gta-sa".to_string(),
            profile: Some("p".to_string()),
            pid: std::process::id(),
            save_roots: vec![live.clone()],
            once: true,
            heartbeat_secs: 1,
        })
        .fixture("hook");
        let ingested = ingest_runtime_response(&root, &request.request.id)
            .fixture("ingest");
        assert_eq!(ingested.format.as_deref(), Some("runtime-save-tree"));
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index
                .revisions
                .iter()
                .any(|revision| revision.id == ingested.revision
                    && revision.capture_provider.as_deref() == Some("runtime"))
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn requests_and_ingests_a_runtime_capture_from_its_own_staging_directory()
    {
        let root = fixture();
        write_bridge(&root, unix_now(), &["save-capture"]);
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_3 =
            super::super::save_inspect::sample_save_bytes(SECOND_MONEY, SECOND_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_3,
        )
        .fixture("save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("set");

        let report =
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "after mission",
            make_active: true,
        })
                .fixture("request");
        let staging = PathBuf::from(&report.request.artifact_root);
            let sample_save_bytes_value_2 =
            super::super::save_inspect::sample_save_bytes(THIRD_MONEY, THIRD_MISSIONS);
        fs::write(
            staging.join("GTASAsf2.b"),sample_save_bytes_value_2,
        )
        .fixture("captured save");
        let tree = hash_tree(&staging).fixture("hash");
        let response = serde_json::json!({
            "version": 1,
            "request_id": report.request.id,
            "status": "ok",
            "artifact_root": staging,
            "format": "runtime-save-tree",
            "sha256": tree.tree_sha256,
            "captured_unix": unix_now(),
        });
        fs::create_dir_all(responses_root(&root)).fixture("responses");
            let response_path_value_2 = response_path(&root, &report.request.id);
        fs::write(
            response_path_value_2,
            serde_json::to_string_pretty(&response).fixture("response"),
        )
        .fixture("write response");

        let ingested = ingest_runtime_response(&root, &report.request.id).fixture("ingest");
        assert!(ingested.made_active);
        assert_eq!(ingested.format.as_deref(), Some("runtime-save-tree"));
        let index = read_save_set_index(&root, "main").fixture("index");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == ingested.revision)
            .fixture("revision");
        assert_eq!(revision.capture_provider.as_deref(), Some("runtime"));
        assert_eq!(
            revision.capture_format.as_deref(),
            Some("runtime-save-tree")
        );
        assert_eq!(index.active.as_deref(), Some(ingested.revision.as_str()));

        // A response may not redirect the manager to an arbitrary directory.
        let report =
            request_runtime_capture(RuntimeCaptureSpec {
            game_root: &root,
            profile: "p",
            save_set: "main",
            reason: "again",
            make_active: false,
        })
                .fixture("request");
        fs::create_dir_all(root.join("elsewhere")).fixture("elsewhere");
        let response = serde_json::json!({
            "version": 1,
            "request_id": report.request.id,
            "status": "ok",
            "artifact_root": root.join("elsewhere"),
            "captured_unix": unix_now(),
        });
            let response_path_value = response_path(&root, &report.request.id);
        fs::write(
            response_path_value,
            serde_json::to_string_pretty(&response).fixture("response"),
        )
        .fixture("write response");
        let error = ingest_runtime_response(&root, &report.request.id)
            .expect_err("arbitrary path");
        assert!(format!("{error}").contains("not the request's staging directory"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-runtime-bridge-{}-{}-{unique}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("runtime")).fixture("runtime");
        return root;
    }

    fn write_bridge(root: &Path, heartbeat_unix: u64, capabilities: &[&str])
    {
        let manifest = serde_json::json!({
            "version": 1,
            "adapter": "gta-sa",
            "pid": std::process::id(),
            "pid_start": process_start_ticks(std::process::id()),
            "started_unix": unix_now(),
            "heartbeat_unix": heartbeat_unix,
            "capabilities": capabilities,
            "profile": "p",
            "save_roots": ["live"],
        });
        fs::write(
            bridge_path(root),
            serde_json::to_string_pretty(&manifest).fixture("manifest"),
        )
        .fixture("write bridge");
    }
}
