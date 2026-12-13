
#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::update_check::DownloadInfo;

    #[test]
    fn proposes_and_authorizes_a_batch_rollback()
    {
        let root = fixture();
        write_batch_fixture(&root, "batch-1");
        let report = propose_rollback_operation(&root, "batch-1").fixture("propose");
        assert_eq!(report.operation.state, OperationState::PendingAuthorization);
        assert_eq!(report.operation.subject.target, "update-batch");
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items.len(), 1);
        assert_eq!(proposal.items[0].source_kind, "rollback");
        let digest = proposal.authorization_digest.clone();
        let error = require_authorized_update(&root, &report.operation.id, "batch-1")
            .expect_err("an update permission does not authorize a rollback");
        assert!(format!("{error}").contains("update-batch"), "{error}");
        authorize_operation(&root, &report.operation.id, &digest).fixture("authorize");
        require_authorized_rollback(&root, &report.operation.id, "batch-1")
            .fixture("authorized rollback");
        // A batch changed after authorization invalidates the permission.
        write_batch_fixture(&root, "batch-1");
        let path = state_directory(&root)
            .join("update")
            .join("batches")
            .join("batch-1.json");
        let text = fs::read_to_string(&path).fixture("batch");
        let tampered = text.replace("\"applied\"", "\"failed\"");
        fs::write(&path, tampered).fixture("tamper");
        let error = require_authorized_rollback(&root, &report.operation.id, "batch-1")
            .expect_err("changed batch");
        assert!(format!("{error}").contains("no longer matches"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn write_batch_fixture(root: &Path, batch_id: &str)
    {
        let path = state_directory(root)
            .join("update")
            .join("batches")
            .join(format!("{batch_id}.json"));
        fs::create_dir_all(path.parent().fixture("batch dir")).fixture("batches");
        fs::write(
            &path,
            format!(
                r#"{{"version":1,"batch_id":"{batch_id}","plan_id":"plan-1","created_unix":1,"profile":"p","items":[{{"mod_id":"alpha","from_version":"1","to_version":"2","captured_key":"version-key","status":"applied"}}],"status":"applied","notes":[]}}"#
            ),
        )
        .fixture("batch");
    }

    #[test]
    fn proposes_and_authorizes_a_permanent_deployment()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .fixture("payload");
        let report =
            propose_deploy_operation(&game_root, &package, OptionSelection::DeclaredOnly)
                .fixture("propose");
        assert_eq!(report.operation.subject.target, "deployment-package");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        require_authorized_deploy(
            &game_root,
            &report.operation.id,
            &package,
            OptionSelection::DeclaredOnly,
        )
        .fixture("authorized deploy");
        let error = require_authorized_deploy(
            &game_root,
            &report.operation.id,
            &package,
            OptionSelection::IncludeAll,
        )
        .expect_err("option selection changed");
        assert!(format!("{error}").contains("different package"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_patch_preview_reads_the_file_line_by_line()
    {
        // The preview read the target with a one-line decoder that drops
        // every control character, newlines included: a three-line file
        // became one line, so the preview counted one line and reported a
        // line-matching patch as matching nothing.
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(game_root.join("data")).fixture("game");
        fs::write(game_root.join("data").join("test.cfg"), "a=1\r\nb=2\r\nc=3\r\n").fixture("config");
        let profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("profile");
        let operations = vec![serde_json::json!({
            "op": "replace-line",
            "match": "b=2",
            "line": "b=5"
        })];

        let report = propose_patch_operation(&game_root, "p", "data/test.cfg", operations)
            .fixture("propose patch");

        let preview = report
            .operation
            .phases
            .iter()
            .find(|phase| phase.kind == OperationPhaseKind::Preview)
            .fixture("preview phase");
        assert!(
            preview.evidence.iter().any(|line| line == "1 patch(es) would apply; 0 would not match"),
            "{:?}",
            preview.evidence
        );
        assert!(
            preview.evidence.iter().any(|line| line.starts_with("3 line(s) before")),
            "{:?}",
            preview.evidence
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_authorizes_and_applies_a_profile_patch()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(game_root.join("data")).fixture("game");
        fs::write(game_root.join("data").join("test.cfg"), "a=1\n").fixture("config");
        let profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("profile");
        let operations = vec![serde_json::json!({
            "op": "append-line",
            "line": "b=2"
        })];
        let report = propose_patch_operation(
            &game_root,
            "p",
            "data/test.cfg",
            operations.clone(),
        )
        .fixture("propose patch");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        assert!(
            report
                .operation
                .phases
                .iter()
                .any(|phase| phase.kind == OperationPhaseKind::Authorization)
        );
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        let authorized = require_authorized_patch(&game_root, &report.operation.id)
            .fixture("authorized patch");
        assert_eq!(authorized.state, OperationState::Authorized);
        begin_operation_execution(&game_root, &report.operation.id).fixture("begin");
        let applied =
            apply_patch_operation(&game_root, &report.operation.id).fixture("apply");
        assert_eq!(applied, 1);
        let stored = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("p.json"),
        )
        .fixture("profile");
        let patches = parse_profile_patches(&stored.extra).fixture("patches");
        assert_eq!(
            patches.get("data/test.cfg").map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_and_rechecks_a_library_import()
    {
        let root = fixture();
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        fs::create_dir_all(package.join("modloader").join("demo")).fixture("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .fixture("payload");
        let report = propose_import_operation(
            &game_root,
            &package,
            Some("demo"),
            OptionSelection::DeclaredOnly,
        )
        .fixture("propose import");
        assert_eq!(report.operation.kind, "propose-import");
        assert_eq!(report.operation.subject.target, "import-package");
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items[0].mod_id, "demo");
        let digest = proposal.authorization_digest.clone();
        let error = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("other-id"),
            include_all_options: false,
        })
        .expect_err("different id is not authorized");
        assert!(format!("{error}").contains("different package"), "{error}");
        authorize_operation(&game_root, &report.operation.id, &digest)
            .fixture("authorize");
        let (operation, preview) = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("demo"),
            include_all_options: false,
        })
        .fixture("authorized import");
        assert_eq!(operation.state, OperationState::Authorized);
        assert_eq!(preview.package_id, "demo");
        assert!(preview.plan_digest.starts_with("sha256:"));

        // Changing the package after authorization invalidates the permission.
        fs::write(
            package.join("modloader").join("demo").join("new.txt"),
            b"changed",
        )
        .fixture("change package");
        let error = require_authorized_import(AuthorizedImportQuery {
            game_root: &game_root,
            operation_id: &report.operation.id,
            package: &package,
            as_id: Some("demo"),
            include_all_options: false,
        })
        .expect_err("changed package");
        assert!(
            format!("{error}").contains("no longer matches")
                || format!("{error}").contains("changed after"),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn proposes_authorizes_and_refuses_a_changed_plan()
    {
        let root = fixture();
        let report = propose_update_operation(&root, "plan-1").fixture("propose");
        assert_eq!(report.operation.state, OperationState::PendingAuthorization);
        let listed = list_operations(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, report.operation.id);
        // A damaged record is skipped instead of hiding the readable ones.
        fs::write(
            state_directory(&root)
                .join("operations")
                .join("damaged.json"),
            b"{not json",
        )
        .fixture("damaged record");
        let listed = list_operations(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, report.operation.id);
        let proposal = report.operation.proposal.as_ref().fixture("proposal");
        assert_eq!(proposal.items.len(), 1);
        assert!(proposal.items_requiring_archive.is_empty());
        let digest = proposal.authorization_digest.clone();
        let phases = report
            .operation
            .phases
            .iter()
            .map(|phase| phase.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            phases,
            vec![
                OperationPhaseKind::Inspection,
                OperationPhaseKind::Proposal,
                OperationPhaseKind::Preview,
                OperationPhaseKind::Validation,
                OperationPhaseKind::Authorization,
            ]
        );

        let wrong = authorize_operation(&root, &report.operation.id, "sha256:nope")
            .expect_err("wrong digest");
        assert!(format!("{wrong}").contains("does not match"));
        let authorized = authorize_operation(&root, &report.operation.id, &digest)
            .fixture("authorize");
        assert_eq!(authorized.operation.state, OperationState::Authorized);
        let checked = require_authorized_update(&root, &report.operation.id, "plan-1")
            .fixture("authorized plan");
        assert_eq!(checked.state, OperationState::Authorized);

        // Editing the plan after authorization invalidates the permission.
        let mut plan = read_update_plan(&root, "plan-1").fixture("plan");
        plan.items[0].download.sha256 = Some("sha256:other".to_string());
        write_update_plan(&root, &plan).fixture("tamper plan");
        let error = require_authorized_update(&root, &report.operation.id, "plan-1")
            .expect_err("tampered plan");
        assert!(format!("{error}").contains("no longer matches"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn execution_and_verification_are_recorded_as_terminal_phases()
    {
        let root = fixture();
        let report = propose_update_operation(&root, "plan-1").fixture("propose");
        let digest = report
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        authorize_operation(&root, &report.operation.id, &digest).fixture("authorize");
        begin_operation_execution(&root, &report.operation.id).fixture("begin");
        finish_operation_execution(
        &root,
        &report.operation.id,
        ExecutionRecord {
            failed: false,
            summary: "applied 1 item(s)".to_string(),
            evidence: vec!["alpha: applied".to_string()],
        },
        )
        .fixture("finish");
        record_operation_verification(
        &root,
        &report.operation.id,
        VerificationRecord {
            verified: true,
            summary: "all item(s) reached a terminal applied state".to_string(),
            evidence: vec!["alpha: applied".to_string()],
        },
        )
        .fixture("verify");
        let operation = read_operation(&root, &report.operation.id).fixture("read");
        assert_eq!(operation.state, OperationState::Verified);
        let kinds = operation
            .phases
            .iter()
            .map(|phase| phase.kind)
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            vec![
                OperationPhaseKind::Inspection,
                OperationPhaseKind::Proposal,
                OperationPhaseKind::Preview,
                OperationPhaseKind::Validation,
                OperationPhaseKind::Authorization,
                OperationPhaseKind::Execution,
                OperationPhaseKind::Verification,
            ]
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-operation-{}-{}-{unique}",
            std::process::id(),
            unix_now()
        ));
        let plan = UpdatePlan {
            version: 1,
            plan_id: "plan-1".to_string(),
            created_unix: 1,
            profile: "p".to_string(),
            items: vec![UpdatePlanItem {
                mod_id: "alpha".to_string(),
                from_version: Some("1".to_string()),
                to_version: "2".to_string(),
                source_kind: "github".to_string(),
                page_url: None,
                include: true,
                is_dependency: false,
                dependency_of: Vec::new(),
                confidence: Some(1.0),
                download: DownloadInfo {
                    size: Some(SAMPLE_DOWNLOAD_SIZE),
                    url: Some("https://example.invalid/alpha.zip".to_string()),
                    name: Some("alpha.zip".to_string()),
                    sha256: Some("sha256:abc".to_string()),
                },
                compatibility: None,
            }],
            skipped: vec!["beta: no source".to_string()],
            notes: Vec::new(),
        };
        write_update_plan(&root, &plan).fixture("write plan");
        return root;
    }
}
