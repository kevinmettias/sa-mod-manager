#[cfg(test)]
mod restore_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_dry_run_restore_leaves_the_steam_config_alone()
    {
        // `steam intercept restore-backup --dry-run` passed the --yes gate as
        // a dry run, then copied the backup over localconfig.vdf: Steam lost
        // every change made since the backup while the user asked to look.
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-restore-dry-run-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let localconfig = base.join("config").join("localconfig.vdf");
        let backups = base.join("config").join("steam-backups");
        std::fs::create_dir_all(&backups).fixture("create fixture");
        std::fs::write(&localconfig, b"current Steam settings").fixture("write localconfig");
        let backup = backups.join("1700000000-localconfig.vdf");
        std::fs::write(&backup, b"older Steam settings").fixture("write backup");
        let hash = sha256_file(&backup).fixture("hash backup");
        std::fs::write(sidecar_path(&backup), hash).fixture("write sidecar");
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: Path::new("shim.exe"),
            manager: Path::new("sa-mod-manager.exe"),
            account: None,
            steam_root: None,
            localconfig: Some(&localconfig),
            replace: false,
            dry_run: true,
        };

        let chosen = restore_steam_intercept_backup(&request).fixture("preview the restore");

        assert_eq!(chosen, backup, "the preview names the backup a restore would use");
        assert_eq!(
            std::fs::read(&localconfig).fixture("read localconfig"),
            b"current Steam settings",
            "a dry run leaves Steam's config as it is"
        );
        assert!(!base.join("config").join("steam-launch-options.json").exists(), "and writes no record");
        std::fs::remove_dir_all(&base).fixture("remove fixture");
    }
}
