//! One search over many files: a folder, or everything that the mods of a game bring along.

use crate::parsing::collect_files_recursive;
use crate::prelude::{AppError, BTreeMap, Path, PathBuf};
use crate::workspace::archive_contents::inspect_archive;
use crate::workspace::mod_inspect::list_imported_mods;
use sa_mod_manager_byte_editing::search::{Match, Query, SearchOptions, find_all};
use sa_mod_manager_byte_editing::source::{ByteSource, FileBytes};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// More threads than this only wait for the disk.
const MOST_THREADS: usize = 8;
/// So many bytes are kept of each place, to show what stands there.
const SHOWN_BYTES: usize = 16;

/// Files that belong together under one name: a folder, or a mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileGroup
{
    pub name: String,
    pub root: PathBuf,
    pub files: Vec<PathBuf>,
}

/// One place in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundPlace
{
    pub found: Match,
    /// What stands there, to be shown.
    pub bytes: Vec<u8>,
    /// The file in the archive that it belongs to, and how far it is from its beginning.
    pub inside: Option<(String, u64)>,
}

/// A file in which something was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundInFile
{
    /// The name of its group, and the file as it is called in there.
    pub group: String,
    pub name: String,
    pub path: PathBuf,
    pub places: Vec<FoundPlace>,
    /// There are more than were asked for.
    pub is_cut: bool,
}

/// What a search over many files came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoundInFiles
{
    pub files: Vec<FoundInFile>,
    pub searched: usize,
    /// Files that could not be read, with the reason.
    pub not_read: Vec<(PathBuf, String)>,
}

/// Whether the name of the file is one of `names`, where `*` stands for anything. Without names every file is.
fn is_named(path: &Path, names: &[String]) -> bool
{
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    return names.is_empty() || names.iter().any(|pattern| return fits(&name, &pattern.to_lowercase()));
}

fn fits(name: &str, pattern: &str) -> bool
{
    let Some((before, rest)) = pattern.split_once('*') else
    {
        return name == pattern;
    };
    let Some(name) = name.strip_prefix(before) else
    {
        return false;
    };
    // Every way the star can be filled, the shortest first.
    return name.char_indices().map(|(index, _)| return index).chain([name.len()]).any(|from| return fits(name.get(from..).unwrap_or_default(), rest));
}

/// The files below a folder.
pub fn files_of_folder(folder: &Path, names: &[String]) -> Result<Vec<FileGroup>, AppError>
{
    let mut files = collect_files_recursive(folder)?;
    files.retain(|path| return is_named(path, names));
    return Ok(vec![FileGroup { name: String::new(), root: folder.to_path_buf(), files }]);
}

/// The files of every mod that was imported for a game, each under the id of its mod.
pub fn files_of_mods(game_root: &Path, names: &[String]) -> Result<Vec<FileGroup>, AppError>
{
    let mut groups = Vec::new();
    for imported in list_imported_mods(game_root)?
    {
        let Some(root) = imported.source_root.map(PathBuf::from).filter(|root| return root.exists()) else
        {
            continue;
        };
        let mut files = collect_files_recursive(&root)?;
        files.retain(|path| return is_named(path, names));
        groups.push(FileGroup { name: imported.id, root, files });
    }
    groups.sort_by(|first, second| return first.name.cmp(&second.name));
    return Ok(groups);
}

/// Search every file, several at a time. `options.limit` is for each file. What was found before `is_stopped`
/// is told is kept.
#[must_use]
pub fn find_in_files(groups: &[FileGroup], query: &Query, options: SearchOptions, is_stopped: &AtomicBool) -> FoundInFiles
{
    let all: Vec<(&FileGroup, &PathBuf)> = groups.iter().flat_map(|group| return group.files.iter().map(move |file| return (group, file))).collect();
    let next = AtomicUsize::new(0);
    let found: Mutex<Vec<(usize, Result<Option<FoundInFile>, String>)>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(MOST_THREADS).min(all.len());
    std::thread::scope(|scope| {
        for _ in 0..threads
        {
            scope.spawn(|| {
                while !is_stopped.load(Ordering::Relaxed)
                {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some((group, path)) = all.get(index) else
                    {
                        break;
                    };
                    let done = find_in_file(group, path, query, options);
                    found.lock().unwrap_or_else(PoisonError::into_inner).push((index, done));
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
    // In the order of the names, whichever thread was first.
    found.sort_by_key(|(index, _)| return *index);
    let mut told = FoundInFiles { searched: found.len(), ..FoundInFiles::default() };
    for (index, done) in found
    {
        match done
        {
            Ok(file) => told.files.extend(file),
            Err(why) => told.not_read.extend(all.get(index).map(|(_, path)| return ((*path).clone(), why))),
        }
    }
    return told;
}

/// Files with an ending that nobody can read as an archive are not tried again after so many.
const MOST_TRIED: usize = 3;

/// Say for each place in an archive which file in it the place belongs to. `game` is the game whose archives they
/// are; without one it is found out from where the archive lies.
pub fn name_insides(found: &mut FoundInFiles, game: Option<&Path>)
{
    let mut failed: BTreeMap<String, usize> = BTreeMap::new();
    for file in &mut found.files
    {
        let ending = file.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if failed.get(&ending).is_some_and(|count| return *count >= MOST_TRIED)
        {
            continue;
        }
        let Ok(archive) = inspect_archive(&file.path, game, usize::MAX, None) else
        {
            let count = failed.entry(ending).or_default();
            *count = count.saturating_add(1);
            continue;
        };
        // One that can be read counts for all with this ending.
        failed.insert(ending, 0);
        let mut entries = archive.sample;
        entries.sort_by_key(|entry| return entry.offset);
        for place in &mut file.places
        {
            let before = entries.partition_point(|entry| return entry.offset <= place.found.at);
            let entry = before.checked_sub(1).and_then(|index| return entries.get(index));
            place.inside = entry.filter(|entry| return place.found.at < entry.offset.saturating_add(entry.bytes)).map(|entry| return (entry.name.clone(), place.found.at.saturating_sub(entry.offset)));
        }
    }
}

fn find_in_file(group: &FileGroup, path: &Path, query: &Query, options: SearchOptions) -> Result<Option<FoundInFile>, String>
{
    let source = FileBytes::open(path).map_err(|why| return why.to_string())?;
    // One more than asked for says whether there are more.
    let one_more = SearchOptions { limit: options.limit.saturating_add(1), ..options };
    let mut found = find_all(&source, 0..source.end(), query, one_more);
    if found.is_empty()
    {
        return Ok(None);
    }
    let is_cut = found.len() > options.limit;
    found.truncate(options.limit);
    let name = path.strip_prefix(&group.root).ok().filter(|name| return !name.as_os_str().is_empty()).unwrap_or(path);
    return Ok(Some(FoundInFile {
        group: group.name.clone(),
        name: name.display().to_string(),
        path: path.to_path_buf(),
        places: found.into_iter().map(|found| return FoundPlace { found, bytes: source.bytes_up_to(found.at, found.length.max(SHOWN_BYTES)), inside: None }).collect(),
        is_cut,
    }));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::prelude::fs;
    use crate::test_support::test_fixture_root;
    use sa_mod_manager_byte_editing::values::ValueKind;

    fn folder(name: &str) -> PathBuf
    {
        let root = test_fixture_root(name).join("mods");
        fs::create_dir_all(root.join("deep").join("er")).expect("folders");
        for (path, bytes) in [("one.asi", &b"__gold__gold"[..]), ("deep/two.dll", b"gold"), ("deep/er/three.txt", b"nothing"), ("empty.asi", b"")]
        {
            fs::write(root.join(path), bytes).expect("a file");
        }
        return root;
    }

    fn gold() -> Query
    {
        return Query::of(ValueKind::parse("text").expect("a kind"), "gold").expect("a query");
    }

    #[test]
    fn every_file_below_a_folder_is_searched()
    {
        let groups = files_of_folder(&folder("many-files"), &[]).expect("a folder");
        let found = find_in_files(&groups, &gold(), SearchOptions { limit: 1, ..SearchOptions::default() }, &AtomicBool::new(false));
        assert_eq!((found.searched, found.not_read.len()), (4, 0));
        let told: Vec<_> = found.files.iter().map(|file| return (file.name.replace('\\', "/"), file.places[0].found.at, file.is_cut)).collect();
        assert_eq!(told, [("deep/two.dll".to_string(), 0, false), ("one.asi".to_string(), 2, true)]);
        assert_eq!(found.files[1].places[0].bytes, b"gold__gold");
    }

    #[test]
    fn only_files_with_the_names_that_were_asked_for_are_searched()
    {
        let root = folder("many-files-named");
        let count = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(ToString::to_string).collect();
            return files_of_folder(&root, &names).expect("a folder")[0].files.len();
        };
        assert_eq!([count(&["*.asi"]), count(&["*.ASI", "*.dll"]), count(&["t*"]), count(&["*o*"]), count(&["one.asi"]), count(&["one"])], [2, 3, 2, 2, 1, 0]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_and_a_stopped_search_ends()
    {
        let root = folder("many-files-gone");
        let mut groups = files_of_folder(&root, &[]).expect("a folder");
        groups[0].files.push(root.join("gone.bin"));
        let found = find_in_files(&groups, &gold(), SearchOptions::default(), &AtomicBool::new(false));
        assert_eq!((found.files.len(), found.not_read.len()), (2, 1));
        let stopped = find_in_files(&groups, &gold(), SearchOptions::default(), &AtomicBool::new(true));
        assert_eq!((stopped.files.len(), stopped.searched), (0, 0));
    }
}
