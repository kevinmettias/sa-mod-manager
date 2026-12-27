//! Whose saves a save folder holds. Each folder has one record, changed only
//! when the answer changes: a session left its set's saves there, changes made
//! outside a session were kept, or a set was created from saves nobody held.
//!
//! The records lie beside the manager's settings, not in a game's state: two
//! installs of a game can use the same save folder.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use std::cmp::Reverse;

use crate::prelude::*;
use super::super::content_identity::sha256_bytes;
use super::{
    SaveRootManifest, SaveRootSource, SaveSetIndex, manifest_differences, manifest_for_roots, read_save_set_index,
};
use super::index_files::{is_save_set_present, list_save_sets};

const RECORDS_DIRECTORY: &str = "save-folders";

/// How much of a folder's digest names its record.
const RECORD_NAME_LENGTH: usize = 16;

/// A save set of one install.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HoldingSet
{
    pub game_root: PathBuf,
    pub name: String,
}

impl HoldingSet
{
    pub fn new(game_root: &Path, name: &str) -> Self
    {
        return Self { game_root: game_root.to_path_buf(), name: name.to_string() };
    }

    /// Whether this is the set `name` of the install at `game_root`. Set names
    /// are folder names, which Windows does not tell apart by case.
    pub fn is(&self, game_root: &Path, name: &str) -> bool
    {
        return self.name.eq_ignore_ascii_case(name) && folder_name(&self.game_root) == folder_name(game_root);
    }

    /// Whether the set's install is not there: removed, or on a drive that is
    /// not connected. Nothing can be kept in the set then.
    pub(crate) fn is_install_gone(&self) -> bool
    {
        return !self.game_root.is_dir();
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FolderRecord
{
    version: u32,
    folder: String,
    /// Every folder of the session that wrote this, in its order.
    session_folders: Vec<String>,
    /// The install that `set` belongs to.
    game_root: String,
    /// The set these saves belong to, or `None` when no set holds them: they
    /// are the player's own.
    set: Option<String>,
    /// The revision of `set` these saves are. No other set has it, not even one
    /// that was made from the same saves.
    revision: Option<String>,
    /// The install whose session wrote this.
    recorded_by: String,
    /// What the folder held when this was recorded.
    live: SaveRootManifest,
}

/// Whose saves the folders of one session hold.
#[derive(Clone, Debug)]
pub struct FolderHolder
{
    /// `None` when no set holds them, or when the folders do not agree. The
    /// saves are then given back after a session, and nothing claims them.
    pub set: Option<HoldingSet>,
    /// The revision of that set they hold.
    revision: Option<String>,
    /// What the folders held when that was recorded.
    pub live: Vec<SaveRootManifest>,
    /// The folders' records do not say this: it was worked out from the sets.
    is_worked_out: bool,
}

impl FolderHolder
{
    /// Who holds these folders, for a launch of `save_set`. `actual` is what
    /// they hold now.
    pub fn find(
        game_root: &Path,
        save_set: &str,
        roots: &[SaveRootSource<'_>],
        actual: &[SaveRootManifest],
    ) -> Self
    {
        let folders = folder_names(roots);
        let records: Vec<Option<FolderRecord>> = folders
            .iter()
            .map(|folder| return FolderRecord::read(&record_path(game_root, folder)))
            .collect();
        let is_unrecorded = records.iter().all(Option::is_none);
        let held = if is_unrecorded
        {
            holder_from_indexes(game_root, save_set, roots, actual)
        }
        else
        {
            agreed_holder(&folders, &records)
        };
        if let Some(held) = held
        {
            if !held.set.is_install_gone() && is_save_set_present(&held.set.game_root, &held.set.name)
            {
                return held.into_holder(is_unrecorded);
            }
            // The set was renamed, or its install moved, when a set here has
            // that very revision. The saves of an install that is only gone
            // stay that install's. A set that was removed holds nothing.
            if let Some(here) = held.revision.as_deref().and_then(|id| return set_with_revision(game_root, id))
            {
                return Held { set: here, ..held }.into_holder(true);
            }
            if held.set.is_install_gone()
            {
                return held.into_holder(false);
            }
        }
        // Empty folders have nothing to give back: the launched set may have them.
        let is_empty = actual.iter().all(|root| return root.files.is_empty());
        return Self {
            set: is_empty.then(|| return HoldingSet::new(game_root, save_set)),
            revision: None,
            live: actual.to_vec(),
            is_worked_out: is_unrecorded,
        };
    }

    /// The set that holds these folders when that is not `name`.
    pub fn other_than(
        game_root: &Path,
        name: &str,
        roots: &[SaveRootSource<'_>],
    ) -> Result<Option<HoldingSet>, AppError>
    {
        let actual = manifest_for_roots(game_root, roots)?;
        let holder = Self::find(game_root, name, roots, &actual).set;
        return Ok(holder.filter(|holder| return !holder.is(game_root, name)));
    }

    /// Whose saves one folder holds, whatever other folders its sessions use.
    pub(crate) fn of_folder(game_root: &Path, folder: &Path, actual: &SaveRootManifest) -> Option<HoldingSet>
    {
        if let Some(record) = FolderRecord::read(&record_path(game_root, &folder_name(folder)))
        {
            return record.holding_set();
        }
        let roots = [SaveRootSource { label: &actual.label, path: folder }];
        return Self::find(game_root, "", &roots, std::slice::from_ref(actual)).set;
    }

    /// The folders this set holds, those of one session together, each with
    /// its label.
    pub(crate) fn folders_of(game_root: &Path, name: &str) -> Vec<Vec<(String, PathBuf)>>
    {
        let mut found: Vec<Vec<(String, PathBuf)>> = Vec::new();
        for (_, record) in FolderRecord::all(game_root)
        {
            if !record.holding_set().is_some_and(|set| return set.is(game_root, name))
            {
                continue;
            }
            let folders: Option<Vec<(String, PathBuf)>> = record
                .session_folders
                .iter()
                .map(|folder| {
                    let of_session = FolderRecord::read(&record_path(game_root, folder))?;
                    return Some((of_session.live.label, PathBuf::from(folder)));
                })
                .collect();
            if let Some(folders) = folders
                && !found.contains(&folders)
            {
                found.push(folders);
            }
        }
        return found;
    }

    /// The other install whose session was the last to record who holds this
    /// folder.
    pub(crate) fn recorded_by_another(game_root: &Path, folder: &Path) -> Option<PathBuf>
    {
        let record = FolderRecord::read(&record_path(game_root, &folder_name(folder)))?;
        let install = PathBuf::from(record.recorded_by);
        return (folder_name(&install) != folder_name(game_root)).then_some(install);
    }

    /// Keep an answer that was worked out, so that later sessions of other sets
    /// do not change it.
    pub(crate) fn remember(&self, game_root: &Path, roots: &[SaveRootSource<'_>]) -> Result<(), AppError>
    {
        if !self.is_worked_out
        {
            return Ok(());
        }
        return Self::record(game_root, roots, self.set.as_ref(), self.revision.as_deref(), &self.live);
    }

    /// Record that `set` holds these folders, and which of its revisions that
    /// is, for a session of the install at `game_root`.
    pub fn record(
        game_root: &Path,
        roots: &[SaveRootSource<'_>],
        set: Option<&HoldingSet>,
        revision: Option<&str>,
        live: &[SaveRootManifest],
    ) -> Result<(), AppError>
    {
        let folders = folder_names(roots);
        let owner = set.map_or(game_root, |set| return set.game_root.as_path());
        for (folder, live) in folders.iter().zip(live)
        {
            let record = FolderRecord {
                version: 1,
                folder: folder.clone(),
                session_folders: folders.clone(),
                game_root: absolute(owner).display().to_string(),
                set: set.map(|set| return set.name.clone()),
                revision: revision.map(str::to_string),
                recorded_by: absolute(game_root).display().to_string(),
                live: live.clone(),
            };
            record.write(&record_path(game_root, folder))?;
        }
        return Ok(());
    }

    /// Make every folder this set holds nobody's.
    pub(super) fn release(game_root: &Path, name: &str) -> Result<(), AppError>
    {
        for (path, record) in FolderRecord::all(game_root)
        {
            if record.holding_set().is_some_and(|set| return set.is(game_root, name))
            {
                FolderRecord { set: None, ..record }.write(&path)?;
            }
        }
        return Ok(());
    }

    /// What changed in the folders since they were recorded.
    pub fn changes(&self, actual: &[SaveRootManifest]) -> Vec<String>
    {
        return manifest_differences(&self.live, actual);
    }
}

impl FolderRecord
{
    fn read(path: &Path) -> Option<Self>
    {
        let text = read_capped(path, crate::prelude::MAX_CONTROL_FILE_BYTES).ok()?;
        return serde_json::from_str(&text).ok();
    }

    /// Every record there is, with its file.
    fn all(game_root: &Path) -> Vec<(PathBuf, Self)>
    {
        let Ok(entries) = fs::read_dir(records_directory(game_root)) else {
            return Vec::new();
        };
        return entries
            .flatten()
            .map(|entry| return entry.path())
            .filter_map(|path| return Self::read(&path).map(|record| return (path, record)))
            .collect();
    }

    fn write(&self, path: &Path) -> Result<(), AppError>
    {
        fs::create_dir_all(crate::reporting::containing_directory(path))?;
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| return AppError::Tool(format!("serialize the save folder record: {err}")))?;
        return write_text_atomic(path, &format!("{text}\n"));
    }

    fn holding_set(&self) -> Option<HoldingSet>
    {
        return self.set.as_ref().map(|name| return HoldingSet::new(Path::new(&self.game_root), name));
    }
}

/// A set, and what the folders held when it was found to hold them.
struct Held
{
    set: HoldingSet,
    revision: Option<String>,
    live: Vec<SaveRootManifest>,
}

impl Held
{
    fn into_holder(self, is_worked_out: bool) -> FolderHolder
    {
        return FolderHolder { set: Some(self.set), revision: self.revision, live: self.live, is_worked_out };
    }
}

/// The set every folder's record names, when one session wrote them all.
fn agreed_holder(folders: &[String], records: &[Option<FolderRecord>]) -> Option<Held>
{
    let records: Vec<&FolderRecord> = records.iter().map(Option::as_ref).collect::<Option<_>>()?;
    let first = records.first()?;
    let (set, revision) = (first.holding_set()?, first.revision.clone());
    let is_agreed = records.iter().all(|record| {
        return record.session_folders == folders
            && record.holding_set().is_some_and(|other| return other.is(&set.game_root, &set.name));
    });
    if !is_agreed
    {
        return None;
    }
    let live = records.into_iter().map(|record| return record.live.clone()).collect();
    return Some(Held { set, revision, live });
}

/// The set of this install that has a revision.
fn set_with_revision(game_root: &Path, id: &str) -> Option<HoldingSet>
{
    let sets = list_save_sets(game_root).unwrap_or_default();
    let set = sets.into_iter().find(|set| {
        return read_save_set_index(game_root, &set.name)
            .is_ok_and(|index| return index.revisions.iter().any(|revision| return revision.id == id));
    })?;
    return Some(HoldingSet::new(game_root, &set.name));
}

/// Whether the folder is there or can be made: the nearest folder above it that
/// exists is one. On a drive that is not connected nothing exists.
pub(crate) fn is_reachable(folder: &Path) -> bool
{
    return folder.ancestors().find(|above| return above.exists()).is_some_and(Path::is_dir);
}

/// Where the records are: shared by every install, as the locks on save folders
/// are. Tests keep them inside the fixture.
fn records_directory(game_root: &Path) -> PathBuf
{
    let shared =
        if are_the_persons_folders_in_use() { crate::settings::manager_config_directory() } else { None };
    return shared
        .unwrap_or_else(|| return state_directory(game_root))
        .join(RECORDS_DIRECTORY);
}

fn record_path(game_root: &Path, folder: &str) -> PathBuf
{
    let digest = sha256_bytes(folder.as_bytes());
    let digest = digest.strip_prefix("sha256:").unwrap_or(&digest);
    let name = digest.get(..RECORD_NAME_LENGTH).unwrap_or(digest);
    return records_directory(game_root).join(format!("{name}.json"));
}

fn folder_names(roots: &[SaveRootSource<'_>]) -> Vec<String>
{
    return roots.iter().map(|root| return folder_name(root.path)).collect();
}

/// One spelling for a folder, however a caller wrote it, with links resolved
/// also when it, or folders above it, are gone.
fn folder_name(folder: &Path) -> String
{
    let folder = absolute(folder);
    let resolved = folder.ancestors().find_map(|existing| {
        let resolved = fs::canonicalize(existing).ok()?;
        let below = folder.strip_prefix(existing).ok()?;
        return Some(if below.as_os_str().is_empty() { resolved } else { resolved.join(below) });
    });
    let name = resolved.unwrap_or(folder).display().to_string().replace('\\', "/").to_lowercase();
    return name.trim_start_matches("//?/").trim_end_matches('/').to_string();
}

fn absolute(folder: &Path) -> PathBuf
{
    return std::path::absolute(folder).unwrap_or_else(|_| return folder.to_path_buf());
}

/// The holder according to the sets' indexes, which recorded only what each set
/// last saw in its folder. A set holds that when one of its revisions has the
/// same saves: a set that gave the player's own saves back has none. Among
/// several, the set whose saves are there now, then the one of the newest
/// session that left its saves in place, then the one that captured them last.
fn holder_from_indexes(
    game_root: &Path,
    save_set: &str,
    roots: &[SaveRootSource<'_>],
    actual: &[SaveRootManifest],
) -> Option<Held>
{
    use super::super::save_session::{SaveSession, list_sessions};
    let folders = folder_names(roots);
    let sessions = list_sessions(game_root);
    let folders_of = |session: &SaveSession| -> Vec<String> {
        return session.roots.iter().map(|root| return folder_name(Path::new(&root.path))).collect();
    };
    // A session in a folder that is gone counts too: that folder was moved.
    let is_gone = |session: &SaveSession| -> bool {
        return session.roots.iter().all(|root| return !Path::new(&root.path).exists());
    };
    let last_kept = sessions
        .iter()
        .find(|session| {
            return session.live_owned
                && session.is_finalized()
                && (folders_of(session) == folders || is_gone(session));
        })
        .map(|session| return session.save_set.clone());
    return list_save_sets(game_root)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|set| {
            let index = read_save_set_index(game_root, &set.name).ok()?;
            let (captured, revision) = last_live_revision(&index)?;
            let is_known_here = has_any_file(&index, actual);
            let live = index.last_live?;
            let is_there = manifest_differences(&live, actual).is_empty();
            // What a set last saw may have been in another folder. It is about
            // this one when it is the same, or when the folder was moved: the
            // saves left every place the set was used in, and either some are
            // here, or those places are gone. A place that cannot be reached
            // may still have them.
            let recorded = FolderHolder::folders_of(game_root, &set.name)
                .into_iter()
                .map(|folders| return folders.into_iter().map(|(_, folder)| return folder).collect::<Vec<PathBuf>>());
            let own = sessions.iter().filter(|session| return session.save_set == set.name);
            let is_played_here = own.clone().any(|session| return folders_of(session) == folders);
            let places: Vec<Vec<PathBuf>> = own
                .map(|session| return session.roots.iter().map(|root| return PathBuf::from(&root.path)).collect())
                .chain(recorded.clone())
                .collect();
            let is_recorded_elsewhere = recorded.clone().any(|folders| return is_holding_any(&folders, &live));
            let is_moved = places.iter().all(|folders| {
                return !is_holding_any(folders, &live)
                    && (is_known_here
                        || folders.iter().all(|folder| return !folder.exists() && is_reachable(folder)));
            });
            let is_about_this_folder = is_there || !is_recorded_elsewhere && (is_played_here || is_moved);
            if !is_about_this_folder
            {
                return None;
            }
            let rank = (
                is_there,
                last_kept.as_deref() == Some(set.name.as_str()),
                captured,
                set.name.eq_ignore_ascii_case(save_set),
            );
            return Some((rank, Reverse(set.name.clone()), revision, live));
        })
        .max_by(|left, right| return (&left.0, &left.1).cmp(&(&right.0, &right.1)))
        .map(|(_, Reverse(name), revision, live)| {
            return Held { set: HoldingSet::new(game_root, &name), revision: Some(revision), live };
        });
}

/// Whether these folders still have one of a set's files.
fn is_holding_any(folders: &[PathBuf], live: &[SaveRootManifest]) -> bool
{
    return folders.iter().zip(live).any(|(folder, live)| {
        return live.files.iter().any(|file| return folder.join(&file.path).is_file());
    });
}

/// Whether one of these files is in one of the set's revisions.
fn has_any_file(index: &SaveSetIndex, actual: &[SaveRootManifest]) -> bool
{
    let here: BTreeSet<&str> =
        actual.iter().flat_map(|root| return root.files.iter()).map(|file| return file.sha256.as_str()).collect();
    return index
        .revisions
        .iter()
        .flat_map(|revision| return revision.roots.iter())
        .flat_map(|root| return root.files.iter())
        .any(|file| return here.contains(file.sha256.as_str()));
}

/// The newest revision with the saves a set last left in its folder, and when it
/// was captured; `None` when the set never had them.
fn last_live_revision(index: &SaveSetIndex) -> Option<(u64, String)>
{
    let live = index.last_live.as_ref()?;
    return index
        .revisions
        .iter()
        .filter(|revision| return manifest_differences(&revision.roots, live).is_empty())
        .map(|revision| return (revision.captured_unix, revision.id.clone()))
        .max();
}
