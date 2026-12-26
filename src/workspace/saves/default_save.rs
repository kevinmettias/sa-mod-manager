//! The one default-save rule shared by `progress`, `map` and both panels:
//! the newest save in the live folder while a managed session runs, otherwise
//! the newest save of the profile's bound save set active revision (read from
//! the object store without materializing it), otherwise the newest live save.

use crate::capabilities::SaveMatcher;
use crate::prelude::*;
use crate::workspace::save_sets::{
    profile_save_set, read_save_set_index, save_objects_root,
};
use crate::workspace::save_session::active_session;
use crate::workspace::content_store::ContentStore;
use super::{SavePolicyOverrides, resolve_save_policy, scan_saves_for_rules};

/// Where the default save was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DefaultSaveOrigin
{
    /// The live save folder while a managed session is running.
    LiveSession,
    /// The active revision of a bound save set, read from the object store.
    Vault { set: String, revision: String },
    /// The newest save in the live save root.
    LiveRoot,
}

/// One resolved default save: the logical save path its file name and
/// location come from, the bytes to read, and where those bytes came from.
#[derive(Clone, Debug)]
pub(crate) struct DefaultSave
{
    pub(crate) path: PathBuf,
    pub(crate) bytes: Vec<u8>,
    pub(crate) origin: DefaultSaveOrigin,
}

/// Resolve the default save for the active profile of `game_root`.
pub(crate) fn resolve_default_save(game_root: &Path) -> Result<Option<DefaultSave>, AppError>
{
    let profile_name = crate::workspace::read_active_profile(game_root);
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    return resolve_default_save_with_policy(game_root, &profile_name, &policy);
}

pub(super) fn resolve_default_save_with_policy(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
) -> Result<Option<DefaultSave>, AppError>
{
    let rules = policy.save_rules();

    if let Some(session) = active_session(game_root)
        && session.state == "materialized"
    {
        let root = session
            .roots
            .first()
            .map(|root| return PathBuf::from(&root.path))
            .filter(|path| return !path.as_os_str().is_empty());
        let root = match root
        {
            Some(root) => Some(root),
            None => policy.save_root.folder()?.map(Path::to_path_buf),
        };
        if let Some(root) = root
            && let Some(path) = newest_live_save(&root, rules.as_ref())?
        {
            let bytes = fs::read(&path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            return Ok(Some(DefaultSave {
                path,
                bytes,
                origin: DefaultSaveOrigin::LiveSession,
            }));
        }
    }

    if let Some(save) = vault_default_save(game_root, profile_name, policy)?
    {
        return Ok(Some(save));
    }

    if let Some(root) = policy.save_root.folder()?
        && let Some(path) = newest_live_save(root, rules.as_ref())?
    {
        let bytes = fs::read(&path)
            .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
        return Ok(Some(DefaultSave {
            path,
            bytes,
            origin: DefaultSaveOrigin::LiveRoot,
        }));
    }

    return Ok(None);
}

fn newest_live_save(root: &Path, rules: Option<&SaveRules>) -> Result<Option<PathBuf>, AppError>
{
    let saves = scan_saves_for_rules(root, rules)
        .map_err(|err| return AppError::Usage(format!("scan save folder {}: {err}", root.display())))?;
    let newest = saves
        .into_iter()
        .max_by(|left, right| {
            return left
                .mtime_unix
                .cmp(&right.mtime_unix)
                .then_with(|| return left.path.cmp(&right.path));
        });
    return Ok(newest.map(|save| return PathBuf::from(save.path)));
}

fn vault_default_save(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
) -> Result<Option<DefaultSave>, AppError>
{
    let Ok(profile) = crate::workspace::load_profile_for_edit(game_root, profile_name) else
    {
        return Ok(None);
    };
    let Some(set) = profile_save_set(&profile) else
    {
        return Ok(None);
    };
    let Ok(index) = read_save_set_index(game_root, &set) else
    {
        return Ok(None);
    };
    let Some(active) = index.active.as_deref() else
    {
        return Ok(None);
    };
    let Some(revision) = index.revisions.iter().find(|revision| return revision.id == active) else
    {
        return Ok(None);
    };
    let Some(spec) = &policy.package_saves else
    {
        return Ok(None);
    };
    let matcher = SaveMatcher::resolve(spec)?;
    let mut newest: Option<(u64, String, String)> = None;
    for root in &revision.roots
    {
        for file in &root.files
        {
            let file_name = file.path.rsplit('/').next().unwrap_or(file.path.as_str());
            if !matcher.matches_file_name(game_root, file_name)?
            {
                continue;
            }
            let time = file.mtime_unix_nanos.unwrap_or(0);
            if newest
                .as_ref()
                .is_none_or(|(current, _, _)| return time > *current)
            {
                newest = Some((time, file.sha256.clone(), file.path.clone()));
            }
        }
    }
    let Some((_, sha256, relative)) = newest else
    {
        return Ok(None);
    };
    let store = ContentStore::new(save_objects_root(game_root));
    let object = store.object_path(&sha256);
    let bytes = fs::read(&object)
        .map_err(|err| return AppError::Tool(format!("read save object {}: {err}", object.display())))?;
    // The bytes come from the store; the live folder only completes the path
    // the save is shown under, so the save is found without it too.
    let path = match policy.save_root.as_ref()
    {
        Some(root) => root.join(&relative),
        None => PathBuf::from(relative.rsplit('/').next().unwrap_or(relative.as_str())),
    };
    return Ok(Some(DefaultSave {
        path,
        bytes,
        origin: DefaultSaveOrigin::Vault {
            set,
            revision: revision.id.clone(),
        },
    }));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    use std::time::{Duration, SystemTime};

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|duration| return duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-default-save-{}-{stamp}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&root).fixture("create default save fixture");
        return root;
    }

    fn set_modified_offset(path: &Path, seconds: i64)
    {
        let now = SystemTime::now();
        let offset = Duration::from_secs(seconds.unsigned_abs());
        let time = if seconds >= 0 { now.checked_add(offset) } else { now.checked_sub(offset) }
            .fixture("a time the clock can hold");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(path)
            .fixture("open save for timestamp");
        file.set_modified(time).fixture("set save timestamp");
    }

    fn gta_sa_policy(live_root: &Path, backup: &Path) -> ResolvedSavePolicy
    {
        let spec = SaveSpec {
            strategy: Some(crate::game::SaveStrategy::RuleScan),
            digit_prefix_suffixes: vec![("gtasasf".to_string(), ".b".to_string())],
            ..SaveSpec::default()
        };
        return ResolvedSavePolicy {
            adapter: None,
            package_saves: Some(spec),
            mode: SaveBackupMode::Snapshot,
            save_root: SaveRootLookup::Found(live_root.to_path_buf()),
            backup_dir: backup.to_path_buf(),
            retention: 10,
        };
    }

    fn write_profile(game_root: &Path, name: &str)
    {
        crate::workspace::write_profile_json(
            game_root,
            &ProfileJson {
                name: name.to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
    }

    #[test]
    fn default_save_falls_back_to_the_newest_live_save()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live saves");
        let older = live.join("GTASAsf1.b");
        let newer = live.join("GTASAsf2.b");
        fs::write(&older, b"older").fixture("write older save");
        fs::write(&newer, b"newer").fixture("write newer save");
        set_modified_offset(&older, -60);
        set_modified_offset(&newer, 0);
        let policy = gta_sa_policy(&live, &root.join("backups"));

        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("live default save");
        assert_eq!(save.origin, DefaultSaveOrigin::LiveRoot);
        assert_eq!(save.path, newer);
        assert_eq!(save.bytes, b"newer");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn default_save_prefers_the_active_vault_revision_over_a_newer_live_save()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live saves");
        let save_path = live.join("GTASAsf1.b");
        fs::write(&save_path, b"vault revision").fixture("write vault save");
        write_profile(&root, "p");
        let roots = [crate::workspace::SaveRootSource {
            label: "saves",
            path: live.as_path(),
        }];
        crate::workspace::create_save_set(
            &root,
            "main",
            None,
            crate::workspace::NewSaveSetSource::Live(&roots),
        )
        .fixture("create save set");
        crate::workspace::set_profile_save_set(&root, "p", Some("main"))
            .fixture("bind save set");
        let index = crate::workspace::read_save_set_index(&root, "main")
            .fixture("read save set index");
        let active = index.active.clone().expect("active revision");

        fs::write(&save_path, b"live after session").fixture("change live save");
        set_modified_offset(&save_path, 120);
        let policy = gta_sa_policy(&live, &root.join("backups"));
        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("vault default save");
        assert_eq!(
            save.origin,
            DefaultSaveOrigin::Vault {
                set: "main".to_string(),
                revision: active,
            }
        );
        assert_eq!(save.bytes, b"vault revision");
        assert_eq!(
            fs::read(&save_path).fixture("read live save"),
            b"live after session",
            "reading the vault default must not materialize it into the live folder"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn default_save_reads_the_live_folder_while_a_managed_session_is_materialized()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live saves");
        let save_path = live.join("GTASAsf1.b");
        fs::write(&save_path, b"live session bytes").fixture("write live save");
        write_profile(&root, "p");
        let sessions = crate::reporting::state_directory(&root).join("sessions");
        fs::create_dir_all(&sessions).fixture("create sessions directory");
        let session = serde_json::json!({
            "version": 1,
            "session_id": "active",
            "state": "materialized",
            "save_set": "main",
            "revision": "r",
            "profile": "p",
            "game_root": root.display().to_string(),
            "backend": "test",
            "roots": [{
                "label": "saves",
                "path": live.display().to_string(),
                "pre_files": [],
                "pre_bytes": 0,
            }],
            "started_unix": 1,
            "updated_unix": 1,
            "cloud_sync": false,
            "external_changes": [],
            "live_owned": false,
            "notes": [],
        });
        fs::write(
            sessions.join("active.json"),
            serde_json::to_vec(&session).fixture("encode active session"),
        )
        .fixture("write active session");

        let policy = gta_sa_policy(&live, &root.join("backups"));
        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("live session default save");
        assert_eq!(save.origin, DefaultSaveOrigin::LiveSession);
        assert_eq!(save.path, save_path);
        assert_eq!(save.bytes, b"live session bytes");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
