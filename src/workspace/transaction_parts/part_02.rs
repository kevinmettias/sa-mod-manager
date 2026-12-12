
#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_live_owner_is_not_stale_before_its_journal_exists()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-lock-stale-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let no_session = |_: &Path, _: &str| None;
        let live = LockRecord {
            session_id: "s".to_string(),
            game_root: Some(root.clone()),
            resource: None,
            pid: Some(std::process::id()),
            created_unix: Some(0),
        };
        assert!(!is_lock_stale(&root, &live, no_session));
        let dead = LockRecord {
            session_id: "s".to_string(),
            game_root: Some(root.clone()),
            resource: None,
            pid: Some(u32::MAX - 1),
            created_unix: Some(0),
        };
        assert!(is_lock_stale(&root, &dead, no_session));
        let recent = LockRecord {
            created_unix: Some(unix_now()),
            ..dead
        };
        assert!(!is_lock_stale(&root, &recent, no_session));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn nested_resources_are_detected_as_overlapping()
    {
        assert!(has_resource_overlap("c:/games/saves", "c:/games/saves"));
        assert!(has_resource_overlap(
            "c:/games/saves/episodes",
            "c:/games/saves"
        ));
        assert!(has_resource_overlap(
            "c:/games/saves",
            "c:/games/saves/episodes"
        ));
        assert!(!has_resource_overlap("c:/games/saves", "c:/games/saves2"));
    }
}
