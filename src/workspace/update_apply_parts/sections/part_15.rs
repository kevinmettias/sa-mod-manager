
    #[test]
    fn plan_items_bind_the_artifact_identity()
    {
        let item = UpdateCheckItem {
            mod_id: "m".to_string(),
            current_version: Some("1.0".to_string()),
            latest_version: "2.0".to_string(),
            scheme: "numeric".to_string(),
            relation: "newer".to_string(),
            status: "update-available".to_string(),
            source_kind: "github".to_string(),
            page_url: Some("https://example.invalid/m".to_string()),
            download: DownloadInfo {
                url: Some("https://example.invalid/m.zip".to_string()),
                name: Some("m.zip".to_string()),
                sha256: Some("sha256:abc".to_string()),
                size: Some(SAMPLE_DOWNLOAD_SIZE),
            },
            evidence: None,
            confidence: Some(1.0),
            checked_unix: 1,
        };
        let planned = item_from_check(&item, UpdateItemOrigin::Direct);
        assert_eq!(
            planned.download.url.as_deref(),
            Some("https://example.invalid/m.zip")
        );
        assert_eq!(planned.download.sha256.as_deref(), Some("sha256:abc"));
        assert_eq!(planned.download.name.as_deref(), Some("m.zip"));
        assert_eq!(planned.download.size, Some(SAMPLE_DOWNLOAD_SIZE));
    }
