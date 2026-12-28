//! The one default-save rule shared by `progress`, `map` and both panels:
//! the newest save in the live folder while a managed session of the profile
//! runs or while the folder has progress the profile's save set does not have
//! yet, otherwise the newest save of that set's active revision (read from the
//! object store without materializing it), otherwise the newest live save.
//! That is the save the profile's next launch goes on from.

use crate::capabilities::SaveMatcher;
use crate::prelude::*;
use crate::workspace::save_sets::{
    DatedSave, SaveRecency, SaveRootSource, SetSave, profile_save_set, read_save_set_index, saves_of_revision,
};
use crate::workspace::integrity::is_inside_folder;
use crate::workspace::save_session::{SaveSession, active_session, has_outside_progress};
use super::{SaveFile, SavePolicyOverrides, resolve_save_policy, scan_saves_for_rules};

/// Where the default save was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultSaveOrigin
{
    /// The live save folder while a managed session is running, and the
    /// profile that session plays: the saves there are that profile's. A session
    /// that was cut off plays no more, but has not kept its saves yet either.
    LiveSession { profile: String, is_cut_off: bool },
    /// The active revision of a bound save set, read from the object store.
    Vault(SetSave),
    /// The newest save in the live save root.
    LiveRoot,
}

/// One resolved default save: the logical save path its file name and
/// location come from, the bytes to read, and where those bytes came from.
#[derive(Clone, Debug)]
pub struct DefaultSave
{
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    /// When the game wrote it, in seconds since the Unix epoch, when that is known.
    pub written_unix: Option<u64>,
    pub origin: DefaultSaveOrigin,
}

impl DefaultSave
{
    /// Where the save is, in words. A save of a save set need not be in the
    /// game's folder until its profile is played, so its path there is not named.
    pub fn place(&self) -> String
    {
        return match &self.origin
        {
            DefaultSaveOrigin::Vault(stored) =>
            {
                format!("{}, the newest in the profile's save set `{}`", stored.file_name(), stored.set)
            }
            DefaultSaveOrigin::LiveSession { profile, is_cut_off } =>
            {
                let how = if *is_cut_off { "the last play of profile" } else { "profile" };
                let state = if *is_cut_off { "was cut off" } else { "is being played" };
                format!("{}, the newest in the save folder, where {how} `{profile}` {state}", self.path.display())
            }
            DefaultSaveOrigin::LiveRoot => format!("{}, the newest in the save folder", self.path.display()),
        };
    }
}

/// Resolve the default save for the active profile of `game_root`.
pub fn resolve_default_save(game_root: &Path) -> Result<Option<DefaultSave>, AppError>
{
    let profile_name = crate::workspace::read_active_profile(game_root);
    return resolve_profile_default_save(game_root, &profile_name);
}

/// Resolve the default save for one profile, the active one or another.
pub fn resolve_profile_default_save(
    game_root: &Path,
    profile_name: &str,
) -> Result<Option<DefaultSave>, AppError>
{
    let policy = resolve_save_policy(game_root, profile_name, &SavePolicyOverrides::default());
    return resolve_default_save_with_policy(game_root, profile_name, &policy);
}

/// The session that is being played, with its saves in the live folder.
fn played_session(game_root: &Path) -> Option<SaveSession>
{
    return active_session(game_root).filter(|session| return session.state == "materialized");
}

fn origin_of(session: &SaveSession) -> DefaultSaveOrigin
{
    return DefaultSaveOrigin::LiveSession { profile: session.profile.clone(), is_cut_off: !session.is_in_play() };
}

/// Whether a file lies in the folder a running session plays in, by whichever
/// name of the folder.
pub fn is_in_running_session(game_root: &Path, save: &Path) -> Result<bool, AppError>
{
    let Some(session) = played_session(game_root) else
    {
        return Ok(false);
    };
    let mut folders: Vec<PathBuf> =
        session.roots.iter().filter(|root| return !root.path.is_empty()).map(|root| return PathBuf::from(&root.path)).collect();
    if folders.is_empty()
    {
        let policy = resolve_save_policy(game_root, &session.profile, &SavePolicyOverrides::default());
        folders.extend(policy.save_root.folder()?.map(Path::to_path_buf));
    }
    let own_folder = save.parent().and_then(|folder| return folder.canonicalize().ok());
    return Ok(folders.iter().any(|folder| {
        let is_same_place = own_folder.as_ref().zip(folder.canonicalize().ok()).is_some_and(|(own, played)| {
            return *own == played || is_inside_folder(own, &played);
        });
        return is_same_place || is_inside_folder(save, folder);
    }));
}

pub(super) fn resolve_default_save_with_policy(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
) -> Result<Option<DefaultSave>, AppError>
{
    let rules = policy.save_rules();

    let session = played_session(game_root);
    if let Some(session) = session.as_ref().filter(|session| return session.profile == profile_name)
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
            && let Some((path, written_unix)) = newest_live_save(game_root, &root, rules.as_ref())?
        {
            let bytes = fs::read(&path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            return Ok(Some(DefaultSave {
                path,
                bytes,
                written_unix,
                origin: origin_of(session),
            }));
        }
    }

    if !is_played_outside(game_root, profile_name, policy)?
        && let Some(save) = vault_default_save(game_root, profile_name, policy)?
    {
        return Ok(Some(save));
    }

    if let Some(root) = policy.save_root.folder()?
        && let Some((path, written_unix)) = newest_live_save(game_root, root, rules.as_ref())?
    {
        let bytes = fs::read(&path)
            .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
        return Ok(Some(DefaultSave {
            path,
            bytes,
            written_unix,
            // The folder is shared: while another profile is played, what lies
            // there is what that one is playing.
            origin: session.as_ref().map_or(DefaultSaveOrigin::LiveRoot, origin_of),
        }));
    }

    return Ok(None);
}

/// Whether the save folder is ahead of the profile's save set: it holds that
/// set's saves, and they were changed without the manager.
fn is_played_outside(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
) -> Result<bool, AppError>
{
    let set = crate::workspace::load_profile_for_edit(game_root, profile_name)
        .ok()
        .and_then(|profile| return profile_save_set(&profile));
    let (Some(set), Some(root)) = (set, policy.save_root.folder()?) else {
        return Ok(false);
    };
    let roots = [SaveRootSource { label: "saves", path: root }];
    let adapter = policy.adapter.as_ref().map(|adapter| return adapter.as_str());
    return has_outside_progress(game_root, &set, &roots, adapter);
}

/// Put the saves of one folder in the order they were made, the newest first:
/// the one a panel follows heads the list, whatever a cloud client dated it.
pub fn order_newest_first(game_root: &Path, saves: &mut Vec<SaveFile>)
{
    saves.sort_by(|left, right| {
        return right.mtime_unix.cmp(&left.mtime_unix).then_with(|| return left.name.cmp(&right.name));
    });
    let dated: Vec<DatedSave> = saves.iter().map(dated).collect();
    let newest = SaveRecency::for_game(game_root).newest(&dated).map(|save| return save.path.clone());
    if let Some(at) = newest.and_then(|path| return saves.iter().position(|save| return save.path == path))
    {
        let first = saves.remove(at);
        saves.insert(0, first);
    }
}

fn dated(save: &SaveFile) -> DatedSave
{
    return DatedSave { path: save.path.clone(), written_unix: save.mtime_unix, content: PathBuf::from(&save.path) };
}

fn newest_live_save(
    game_root: &Path,
    root: &Path,
    rules: Option<&SaveRules>,
) -> Result<Option<(PathBuf, Option<u64>)>, AppError>
{
    let saves = scan_saves_for_rules(root, rules)
        .map_err(|err| return AppError::Usage(format!("scan save folder {}: {err}", root.display())))?;
    let saves: Vec<DatedSave> = saves.iter().map(dated).collect();
    let newest = SaveRecency::for_game(game_root).newest(&saves);
    return Ok(newest.map(|save| return (save.content.clone(), recorded_time(save.written_unix))));
}

/// The time a save was written; zero stands for one that nothing recorded.
fn recorded_time(written_unix: u64) -> Option<u64>
{
    return Some(written_unix).filter(|written| return *written > 0);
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
    let mut listed = saves_of_revision(game_root, &set, revision, |name| return matcher.matches_file_name(game_root, name))?;
    let dated: Vec<DatedSave> = listed
        .iter()
        .map(|listed| return DatedSave {
            path: listed.save.file.clone(),
            written_unix: listed.written_unix,
            content: listed.content.clone(),
        })
        .collect();
    let newest = SaveRecency::for_game(game_root).newest(&dated).map(|save| return save.content.clone());
    let Some(at) = newest.and_then(|content| return listed.iter().position(|listed| return listed.content == content)) else
    {
        return Ok(None);
    };
    let listed = listed.swap_remove(at);
    let save = listed.save;
    let bytes = save.read()?;
    // The bytes come from the store; the live folder only completes the path
    // the save is shown under, so the save is found without it too.
    let path = match policy.save_root.as_ref()
    {
        Some(root) => root.join(&save.file),
        None => PathBuf::from(save.file_name()),
    };
    return Ok(Some(DefaultSave {
        path,
        bytes,
        written_unix: recorded_time(listed.written_unix),
        origin: DefaultSaveOrigin::Vault(save),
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
    fn the_newest_save_of_older_revisions_is_the_one_the_game_dated_last()
    {
        // Revisions of an earlier version recorded no times. The first name in
        // the list was then shown as the newest save.
        let root = fixture();
        fs::write(root.join("SR2_pc.exe"), b"exe").fixture("a Saints Row 2 install");
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("create live saves");
        let names = [
            "_1080000010000000000001020126080910.bbsave",
            "_1080000020000000000002020126213040.bbsave",
            "_1080000030000000000003123125235959.bbsave",
        ];
        for name in names
        {
            fs::write(live.join(name), name).fixture("write save");
            set_modified_offset(&live.join(name), -60);
        }
        write_profile(&root, "p");
        let roots = [SaveRootSource { label: "saves", path: live.as_path() }];
        crate::workspace::create_save_set(&root, "main", None, crate::workspace::NewSaveSetSource::Live(&roots))
            .fixture("create save set");
        crate::workspace::set_profile_save_set(&root, "p", Some("main")).fixture("bind save set");
        let mut index = read_save_set_index(&root, "main").fixture("read save set index");
        let revisions = index.revisions.iter_mut().flat_map(|revision| return revision.roots.iter_mut());
        for file in revisions.flat_map(|root| return root.files.iter_mut())
        {
            file.mtime_unix_nanos = None;
        }
        crate::workspace::save_sets::write_save_set_index(&root, &index).fixture("drop the times");
        let policy = ResolvedSavePolicy {
            package_saves: Some(SaveSpec {
                strategy: Some(crate::game::SaveStrategy::RuleScan),
                suffixes: vec![".bbsave".to_string()],
                ..SaveSpec::default()
            }),
            ..gta_sa_policy(&live, &root.join("backups"))
        };

        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("the set's newest save");
        assert_eq!(String::from_utf8_lossy(&save.bytes), names[1]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn default_save_is_the_one_the_next_launch_goes_on_from()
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

        let policy = gta_sa_policy(&live, &root.join("backups"));
        fs::write(&save_path, b"played without the manager").fixture("change live save");
        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("live default save");
        assert_eq!(save.origin, DefaultSaveOrigin::LiveRoot, "the set's next launch keeps it");
        assert_eq!(save.bytes, b"played without the manager");

        // Now the folder holds another set's saves.
        fs::write(&save_path, b"vault revision").fixture("the set's save again");
        crate::workspace::create_save_set(&root, "other", None, crate::workspace::NewSaveSetSource::Live(&roots))
            .fixture("create another save set");
        let other = crate::workspace::save_sets::HoldingSet::new(&root, "other");
        let held = &index.revisions.first().fixture("the first revision").roots;
        crate::workspace::save_sets::FolderHolder::record(&root, &roots, Some(&other), None, held)
            .fixture("the other set was played last");
        fs::write(&save_path, b"live after session").fixture("change live save");
        set_modified_offset(&save_path, 120);
        let save = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve default save")
            .expect("vault default save");
        assert_eq!(
            save.origin,
            DefaultSaveOrigin::Vault(SetSave {
                game_root: root.clone(),
                set: "main".to_string(),
                revision: active,
                folder: "saves".to_string(),
                file: "GTASAsf1.b".to_string(),
            })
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
        write_profile(&root, "q");
        let sessions = crate::reporting::state_directory(&root).join("sessions");
        fs::create_dir_all(&sessions).fixture("create sessions directory");
        let mut session = serde_json::json!({
            "version": 1,
            "session_id": "active",
            "owner_pid": std::process::id(),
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
        assert_eq!(save.origin, DefaultSaveOrigin::LiveSession { profile: "p".to_string(), is_cut_off: false });
        assert_eq!(save.path, save_path);
        assert_eq!(save.bytes, b"live session bytes");
        assert!(is_in_running_session(&root, &save_path).fixture("ask about the played save"));
        let differently = live.join("..").join(live.file_name().expect("the live folder has a name")).join("new.b");
        assert!(is_in_running_session(&root, &differently).fixture("ask about a file that is not there yet"));
        assert!(!is_in_running_session(&root, &root.join("copy.b")).fixture("ask about a copy elsewhere"));

        let shared = resolve_default_save_with_policy(&root, "q", &policy)
            .fixture("resolve another profile's default save")
            .expect("the shared live folder holds a save");
        assert_eq!(
            shared.origin,
            DefaultSaveOrigin::LiveSession { profile: "p".to_string(), is_cut_off: false },
            "the save says which profile is being played"
        );

        let fields = session.as_object_mut().expect("a session is an object");
        fields.insert("owner_pid".to_string(), serde_json::json!(u32::MAX));
        fs::write(sessions.join("active.json"), session.to_string()).fixture("write the session whose launch is gone");
        let left = resolve_default_save_with_policy(&root, "p", &policy)
            .fixture("resolve the save of a play that was cut off")
            .expect("its save is still there");
        assert_eq!(left.origin, DefaultSaveOrigin::LiveSession { profile: "p".to_string(), is_cut_off: true });
        assert!(left.place().contains("the last play of profile `p` was cut off"), "{}", left.place());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
