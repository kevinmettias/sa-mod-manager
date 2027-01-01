//! The folder a module may read, with files laid over it that lie elsewhere. A
//! module then sees a game folder as a run leaves it, and nobody has to copy
//! the files first.

use std::collections::{BTreeMap, VecDeque};
use crate::looks::Looks;
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Files that a module finds in its folder although they lie elsewhere. The
/// host chooses them, so they need not be inside the folder.
#[derive(Clone, Debug, Default)]
pub struct LaidOver
{
    /// By their place in lower case: Windows takes both spellings for one file.
    files: BTreeMap<String, LaidFile>,
}

#[derive(Clone, Debug)]
struct LaidFile
{
    /// The place as it is written, with `/` between folders.
    place: String,
    source: PathBuf,
}

/// What is laid directly into a folder: a file, or a folder that holds some.
pub(crate) enum LaidEntry<'a>
{
    File(&'a Path),
    Folder,
}

impl LaidOver
{
    /// Lay a file over `place`, a path below the folder with `/` between its
    /// parts.
    pub fn lay(&mut self, place: &str, source: PathBuf)
    {
        self.files.insert(place.to_lowercase(), LaidFile { place: place.to_string(), source });
    }

    pub(crate) fn source_of(&self, place: &str) -> Option<&Path>
    {
        return self.files.get(&place.to_lowercase()).map(|file| return file.source.as_path());
    }

    /// The names laid directly into this folder, each once.
    pub(crate) fn entries_of(&self, folder: &str) -> Vec<(&str, LaidEntry<'_>)>
    {
        let is_root = folder.is_empty() || folder == ".";
        let within = if is_root { String::new() } else { format!("{}/", folder.to_lowercase()) };
        let depth = within.matches('/').count();
        let inside = self.files.range(within.clone()..).take_while(|(place, _)| return place.starts_with(&within));
        let mut entries: BTreeMap<String, (&str, LaidEntry<'_>)> = BTreeMap::new();
        for (_, file) in inside
        {
            let mut parts = file.place.split('/').skip(depth);
            let Some(name) = parts.next() else
            {
                continue;
            };
            let entry = if parts.next().is_some() { LaidEntry::Folder } else { LaidEntry::File(&file.source) };
            entries.entry(name.to_lowercase()).or_insert((name, entry));
        }
        return entries.into_values().collect();
    }
}

/// The folder opened for one call.
#[derive(Clone, Copy, Debug)]
pub struct ReadableFolder<'a>
{
    root: &'a Path,
    laid_over: Option<&'a LaidOver>,
}

impl<'a> ReadableFolder<'a>
{
    /// The folder as it is.
    pub fn plain(root: &'a Path) -> Self
    {
        return Self { root, laid_over: None };
    }

    /// The folder with these files in it.
    pub fn with(root: &'a Path, laid_over: &'a LaidOver) -> Self
    {
        return Self { root, laid_over: Some(laid_over) };
    }

    pub(crate) fn opened(self) -> OpenFolder
    {
        let laid_over = self.laid_over.cloned().unwrap_or_default();
        return OpenFolder { root: self.root.canonicalize().ok(), laid_over, looks: RefCell::default(), files: RefCell::default() };
    }
}

/// The same while a module runs.
pub(crate) struct OpenFolder
{
    /// Nothing for a folder that is not there: a module then finds no file.
    pub(crate) root: Option<PathBuf>,
    pub(crate) laid_over: LaidOver,
    /// What the module looked at so far.
    pub(crate) looks: RefCell<Looks>,
    files: RefCell<OpenFiles>,
}

/// So many files stay open while a module runs. It reads one shape after the other out of an
/// archive, and to look for that and open it again takes longer than to read them.
const MOST_OPEN: usize = 8;

/// A file that a module reads, and how long it was when it was opened.
pub(crate) struct OpenedFile
{
    pub(crate) file: File,
    pub(crate) length: u64,
    /// Where it lies, and when it was last changed.
    pub(crate) place: PathBuf,
    pub(crate) changed: Option<std::time::SystemTime>,
}

/// The files that are open, by the names the module has for them. The one that was opened
/// first makes room.
#[derive(Default)]
struct OpenFiles
{
    files: VecDeque<(String, Arc<OpenedFile>)>,
}

impl OpenFolder
{
    /// The file with this name, opened by `open` when it is not open yet.
    pub(crate) fn opened<E>(&self, name: &str, open: impl FnOnce() -> Result<OpenedFile, E>) -> Result<Arc<OpenedFile>, E>
    {
        let known = self.files.borrow().files.iter().find(|(known, _)| return known == name).map(|(_, file)| return Arc::clone(file));
        if let Some(known) = known
        {
            return Ok(known);
        }
        let file = Arc::new(open()?);
        let files = &mut self.files.borrow_mut().files;
        if files.len() >= MOST_OPEN
        {
            files.pop_front();
        }
        files.push_back((name.to_string(), Arc::clone(&file)));
        return Ok(file);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_file_is_opened_once_and_only_a_few_stay_open()
    {
        let folder = ReadableFolder::plain(Path::new(".")).opened();
        let mut times = 0;
        let mut ask = |name: &str| {
            let opened = folder.opened(name, || {
                times += 1;
                return Ok::<_, std::io::Error>(OpenedFile { file: File::open(std::env::current_exe()?)?, length: 7, place: PathBuf::new(), changed: None });
            });
            assert_eq!(opened.expect("it can be opened").length, 7);
            return times;
        };
        assert_eq!([ask("one"), ask("one"), ask("two"), ask("one")], [1, 1, 2, 2]);
        for number in 0..MOST_OPEN
        {
            ask(&format!("other {number}"));
        }
        assert_eq!(ask("one"), 3 + MOST_OPEN, "it had to make room");
        assert_eq!(folder.files.borrow().files.len(), MOST_OPEN);
        let missing = folder.opened("missing", || return Err::<OpenedFile, _>("nowhere"));
        assert_eq!(missing.err(), Some("nowhere"));
    }

    #[test]
    fn what_is_laid_into_a_folder_is_listed_once_by_the_name_it_has()
    {
        let mut laid = LaidOver::default();
        for place in ["CLEO.asi", "CLEO/fxt/a.fxt", "CLEO/fxt/b.fxt", "cleo/Script.cs", "modloader/x/y.dff"]
        {
            laid.lay(place, PathBuf::from("elsewhere").join(place));
        }
        let listed = |folder: &str| {
            let entries = laid.entries_of(folder).into_iter();
            return entries.map(|(name, entry)| return (name, matches!(entry, LaidEntry::Folder))).collect::<Vec<_>>();
        };
        assert_eq!(listed("."), [("CLEO", true), ("CLEO.asi", false), ("modloader", true)]);
        assert_eq!(listed("cleo"), [("fxt", true), ("Script.cs", false)]);
        assert_eq!(listed("CLEO/FXT"), [("a.fxt", false), ("b.fxt", false)]);
        assert!(listed("cle").is_empty(), "the beginning of a name is no folder");
        assert_eq!(laid.source_of("cleo.ASI"), Some(Path::new("elsewhere").join("CLEO.asi").as_path()));
        assert_eq!(laid.source_of("CLEO"), None);
    }
}
