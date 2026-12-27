//! One save inside a save set: reading it, reading a file beside it, and putting
//! an edited one in its place as a revision of its own.

use super::{
    AppError, Path, PathBuf, RevisionStore, SaveFileManifest, SetLock, SaveRootManifest, SaveRootSource, SaveSetRevision,
    fs, is_manifest_path_safe, read_meta, read_save_set_index, revision_directory, revision_from_roots,
    save_content_store, save_metadata_from_roots, store_revision, unix_now, write_meta, write_save_set_index,
};
use super::object_store::ensure_save_object;
use super::revision_store::unique_suffix;
use crate::prelude::{state_directory, write_bytes_atomic};
use crate::workspace::content_identity::sha256_bytes;
use crate::workspace::save_editing::taking_back::{EditStep, is_taking_back, standing_edit};

/// The source of a revision that an edit in the manager made.
pub(crate) const EDITED_REVISION: &str = "edited";

/// What an edit makes of a save, and its time when that is not now.
#[derive(Clone, Copy)]
struct EditedFile<'b>
{
    bytes: &'b [u8],
    saved_at: Option<u64>,
}

/// A save file of one revision of a save set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetSave
{
    pub game_root: PathBuf,
    pub set: String,
    pub revision: String,
    /// The label of the save folder it was captured from.
    pub folder: String,
    /// Its path in that folder, with forward slashes.
    pub file: String,
}

impl SetSave
{
    /// The name of the save file.
    pub fn file_name(&self) -> &str
    {
        return self.file.rsplit('/').next().unwrap_or(self.file.as_str());
    }

    /// Where the save is, in words.
    pub fn place(&self) -> String
    {
        return format!("{} in save set `{}`, revision {}", self.file, self.set, self.revision);
    }

    pub fn read(&self) -> Result<Vec<u8>, AppError>
    {
        let revision = self.captured()?;
        let file = self.manifest_in(&revision).ok_or_else(|| return self.gone())?;
        return self.stored_bytes(&revision, file);
    }

    /// The file `name` captured in the same folder as this save, such as the
    /// profile a game keeps beside its saves.
    pub fn read_beside(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        let revision = self.captured()?;
        let beside = match self.file.rsplit_once('/')
        {
            Some((folder, _)) => format!("{folder}/{name}"),
            None => name.to_string(),
        };
        let found = revision
            .roots
            .iter()
            .find(|root| return root.label == self.folder)
            .and_then(|root| return root.files.iter().find(|file| return file.path.eq_ignore_ascii_case(&beside)));
        return found.map(|file| return self.stored_bytes(&revision, file)).transpose();
    }

    /// Put `edited` in place of this save, under `file_name`, as a revision of
    /// its own that the set goes on from. The revision it was in stays in the
    /// set's history. Refused while the set is played, and when the set went on
    /// from another revision since the save was opened.
    pub fn replace(&self, file_name: &str, edited: &[u8], reason: &str) -> Result<Self, AppError>
    {
        self.refuse_while_played()?;
        super::super::save_session::keep_play_before_moving(&self.game_root, &self.set)?;
        let _changing = SetLock::wait_for(&self.game_root, &self.set)?;
        // The game may have been started while this waited.
        self.refuse_while_played()?;
        let mut index = read_save_set_index(&self.game_root, &self.set)?;
        if index.active.as_deref() != Some(self.revision.as_str())
        {
            return Err(AppError::Usage(format!(
                "save set `{}` went on from another revision after {} was opened, so nothing was written; open it again and repeat the edit",
                self.set,
                self.file_name()
            )));
        }
        let parent = self.captured()?;
        let file = match self.file.rsplit_once('/')
        {
            Some((folder, _)) => format!("{folder}/{file_name}"),
            None => file_name.to_string(),
        };
        let edited_save = Self { file, ..self.clone() };
        let work = state_directory(&self.game_root).join("tmp").join(format!("save-edit-{}", unique_suffix()));
        let saved_at = is_taking_back(reason).then(|| return edited_save.time_of(&index.revisions, edited)).flatten();
        let stored = self.store_edit(&parent, &edited_save, EditedFile { bytes: edited, saved_at }, reason, &work);
        if work.is_dir()
            && let Err(error) = fs::remove_dir_all(&work)
        {
            crate::prelude::log_warn!("could not remove {}: {error}", work.display());
        }
        let revision = stored?;
        let id = revision.id.clone();
        index.active = Some(id.clone());
        index.revisions.push(revision);
        write_save_set_index(&self.game_root, &index)?;
        let mut meta = read_meta(&self.game_root, &self.set)?;
        meta.updated_unix = unix_now();
        write_meta(&self.game_root, &meta)?;
        return Ok(Self { revision: id, ..edited_save });
    }

    /// The edit that gave this save its content, as its revision, and the save as
    /// it was before. `None` when the game wrote it.
    pub(crate) fn edit_that_made_it(&self) -> Result<Option<(SaveSetRevision, Self)>, AppError>
    {
        let index = read_save_set_index(&self.game_root, &self.set)?;
        let in_revision = |id: &str| return index.revisions.iter().find(|revision| return revision.id == id);
        let own = in_revision(&self.revision).ok_or_else(|| return self.gone())?;
        let content = &self.manifest_in(own).ok_or_else(|| return self.gone())?.sha256;
        let edits = index.revisions.iter().filter(|revision| return revision.source == EDITED_REVISION);
        let steps = edits.filter_map(|revision| {
            let after = self.manifest_in(revision)?;
            let parent = in_revision(revision.parent.as_deref()?)?;
            let before = self.before_edit(parent, revision)?;
            return Some(EditStep {
                before: before.sha256.clone(),
                after: after.sha256.clone(),
                is_taking_back: is_taking_back(&revision.reason),
                what: (revision, parent, before),
            });
        });
        return Ok(standing_edit(steps, content).map(|(revision, parent, before)| {
            let before = Self { revision: parent.id.clone(), file: before.path.clone(), ..self.clone() };
            return (revision.clone(), before);
        }));
    }

    /// This save in the revision an edit started from. The edit may have given it
    /// another name.
    fn before_edit<'r>(&self, parent: &'r SaveSetRevision, edited: &SaveSetRevision) -> Option<&'r SaveFileManifest>
    {
        if let Some(file) = self.manifest_in(parent)
        {
            return Some(file);
        }
        let files_of = |revision: &'r SaveSetRevision| {
            return revision.roots.iter().find(|root| return root.label == self.folder).map(|root| return root.files.as_slice());
        };
        let kept: Vec<&str> = edited
            .roots
            .iter()
            .filter(|root| return root.label == self.folder)
            .flat_map(|root| return root.files.iter().map(|file| return file.path.as_str()))
            .collect();
        return files_of(parent)?.iter().find(|file| return !kept.contains(&file.path.as_str()));
    }

    /// The time that a revision has for this save with this content.
    fn time_of(&self, revisions: &[SaveSetRevision], content: &[u8]) -> Option<u64>
    {
        let sha256 = sha256_bytes(content);
        let with_it = revisions.iter().filter_map(|revision| return self.manifest_in(revision));
        return with_it.filter(|file| return file.sha256 == sha256).find_map(|file| return file.mtime_unix_nanos);
    }

    /// Store the parent's files with the edited save among them. `work` is a
    /// folder that looks like the save folder with only that save in it.
    fn store_edit(
        &self,
        parent: &SaveSetRevision,
        edited_save: &Self,
        EditedFile { bytes: edited, saved_at }: EditedFile<'_>,
        reason: &str,
        work: &Path,
    ) -> Result<SaveSetRevision, AppError>
    {
        if !is_manifest_path_safe(&edited_save.file)
        {
            return Err(AppError::Usage(format!("`{}` is no name for a save", edited_save.file)));
        }
        let mut roots = parent.roots.clone();
        let root = roots.iter_mut().find(|root| return root.label == self.folder).ok_or_else(|| return self.gone())?;
        let is_renamed = !edited_save.file.eq_ignore_ascii_case(&self.file);
        if is_renamed && root.files.iter().any(|file| return file.path.eq_ignore_ascii_case(&edited_save.file))
        {
            return Err(AppError::Usage(format!("save set `{}` already has a save {}", self.set, edited_save.file)));
        }
        let file = root.files.iter_mut().find(|file| return file.path == self.file).ok_or_else(|| return self.gone())?;
        let work_file = work.join(&edited_save.file);
        fs::create_dir_all(crate::reporting::containing_directory(&work_file))?;
        write_bytes_atomic(&work_file, edited)?;
        if let Some(saved_at) = saved_at
        {
            super::set_file_mtime_nanos(&work_file, saved_at)?;
        }
        *file = SaveFileManifest {
            path: edited_save.file.clone(),
            sha256: sha256_bytes(edited),
            bytes: u64::try_from(edited.len()).unwrap_or(u64::MAX),
            mtime_unix_nanos: super::file_mtime_nanos(&work_file),
        };
        ensure_save_object(&self.game_root, &work_file, &file.sha256)?;
        refresh_total(root);
        let mut revision = revision_from_roots(&roots, reason, EDITED_REVISION, Some(parent.id.clone()));
        revision.save_metadata =
            save_metadata_from_roots(&self.game_root, &[SaveRootSource { label: &self.folder, path: work }]);
        store_revision(
            &self.set,
            &RevisionStore {
                game_root: &self.game_root,
                revision: &revision,
                manifests: &roots,
                sources: None,
                copy_from: Some(&revision_directory(&self.game_root, &self.set, &parent.id)),
            },
        )?;
        return Ok(revision);
    }

    /// A session's journal names the revision it began from; moving the set
    /// under it would leave its end capturing against another line.
    fn refuse_while_played(&self) -> Result<(), AppError>
    {
        let open = super::super::save_session::active_session(&self.game_root)
            .filter(|session| return session.save_set.eq_ignore_ascii_case(&self.set));
        if let Some(open) = open
        {
            return Err(AppError::Usage(format!(
                "save set `{}` is being played (session `{}`), so nothing was written; edit it after the game has closed",
                self.set, open.session_id
            )));
        }
        return Ok(());
    }

    fn captured(&self) -> Result<SaveSetRevision, AppError>
    {
        let index = read_save_set_index(&self.game_root, &self.set)?;
        return index
            .revisions
            .into_iter()
            .find(|revision| return revision.id == self.revision)
            .ok_or_else(|| return self.gone());
    }

    fn manifest_in<'r>(&self, revision: &'r SaveSetRevision) -> Option<&'r SaveFileManifest>
    {
        return revision
            .roots
            .iter()
            .find(|root| return root.label == self.folder)
            .and_then(|root| return root.files.iter().find(|file| return file.path == self.file));
    }

    /// The content of a captured file: from the shared store, or from the
    /// revision's own folder where older versions kept it.
    fn stored_bytes(&self, revision: &SaveSetRevision, file: &SaveFileManifest) -> Result<Vec<u8>, AppError>
    {
        let path = stored_file(&self.game_root, &self.set, revision, &self.folder, file);
        return fs::read(&path)
            .map_err(|err| return AppError::Tool(format!("read {} of {}: {err}", path.display(), self.place())));
    }

    fn gone(&self) -> AppError
    {
        return AppError::Usage(format!("there is no {}", self.place()));
    }
}

/// Where the content of one captured file is kept.
fn stored_file(
    game_root: &Path,
    set: &str,
    revision: &SaveSetRevision,
    folder: &str,
    file: &SaveFileManifest,
) -> PathBuf
{
    let object = save_content_store(game_root).object_path(&file.sha256);
    if object.is_file()
    {
        return object;
    }
    let position = revision.roots.iter().position(|root| return root.label == folder).unwrap_or(0);
    return revision_directory(game_root, set, &revision.id).join("roots").join(position.to_string()).join(&file.path);
}

fn refresh_total(root: &mut SaveRootManifest)
{
    root.total_bytes = root.files.iter().map(|file| return file.bytes).sum();
}

/// A save of a revision, with what tells it from the others.
#[derive(Clone, Debug)]
pub struct ListedSetSave
{
    pub save: SetSave,
    /// Seconds since the Unix epoch; zero when nothing recorded it.
    pub written_unix: u64,
    pub bytes: u64,
    /// The file that has its content.
    pub content: PathBuf,
}

impl ListedSetSave
{
    /// The hash `revision` has for its content.
    pub(crate) fn sha256_in<'r>(&self, revision: &'r SaveSetRevision) -> Option<&'r str>
    {
        return self.save.manifest_in(revision).map(|file| return file.sha256.as_str());
    }
}

/// The files of a revision that `is_save` takes for saves by their name.
pub fn saves_of_revision(
    game_root: &Path,
    set: &str,
    revision: &SaveSetRevision,
    is_save: impl Fn(&str) -> Result<bool, AppError>,
) -> Result<Vec<ListedSetSave>, AppError>
{
    let mut saves = Vec::new();
    for root in &revision.roots
    {
        for file in &root.files
        {
            let save = SetSave {
                game_root: game_root.to_path_buf(),
                set: set.to_string(),
                revision: revision.id.clone(),
                folder: root.label.clone(),
                file: file.path.clone(),
            };
            if !is_save(save.file_name())?
            {
                continue;
            }
            saves.push(ListedSetSave {
                save,
                written_unix: file.mtime_unix_nanos.unwrap_or(0) / NANOS_PER_SECOND,
                bytes: file.bytes,
                content: stored_file(game_root, set, revision, &root.label, file),
            });
        }
    }
    return Ok(saves);
}

const NANOS_PER_SECOND: u64 = 1_000_000_000;
