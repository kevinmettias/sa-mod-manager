
    #[test]
    fn the_online_item_refuses_to_assume_an_undeclared_policy()
    {
        use crate::prelude::{GameAdapterId, OnlinePolicy, OnlineReadiness};
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Unspecified,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("profile-online p"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::SinglePlayer,
            OnlineReadiness::AuthorizedOffline,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Ok);
        assert!(detail.contains("-scofflineonly"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaIv,
            OnlinePolicy::SinglePlayer,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("refused"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaSa,
            OnlinePolicy::Unspecified,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        assert_eq!(status, GateStatus::Ok, "San Andreas has no online services");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::Unknown,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Attention);
        assert!(detail.contains("unknown"), "{detail}");
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::VerifiedClean,
            "p",
        );
        let status = online.status;
        assert_eq!(status, GateStatus::Ok);
        let online = online_policy_item(
            GameAdapterId::GtaV,
            OnlinePolicy::Online,
            OnlineReadiness::RiskAcknowledged,
            "p",
        );
        let status = online.status;
        let detail = online.detail;
        assert_eq!(status, GateStatus::Ok);
        assert!(detail.contains("acknowledged"), "{detail}");
    }
