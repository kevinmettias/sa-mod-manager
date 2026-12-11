
    #[test]
    fn save_protection_needs_a_resolved_save_root()
    {
        use crate::prelude::SaveBackupMode;
        assert_eq!(
            save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: true, has_save_root: true }).status,
            GateStatus::Ok
        );
        let save_status = save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: true, has_save_root: false });
        let status = save_status.status;
        let note = save_status.note;
        assert_eq!(status, GateStatus::Attention);
        assert!(note.contains("no save root"), "{note}");
        assert_eq!(
            save_policy_status(SaveBackupMode::Snapshot, SaveRootFacts { adapter_present: false, has_save_root: false }).status,
            GateStatus::Ok,
            "without a supported game there is no save folder to protect"
        );
        assert_eq!(
            save_policy_status(SaveBackupMode::Off, SaveRootFacts { adapter_present: true, has_save_root: true }).status,
            GateStatus::Attention
        );
    }
