//! The files of a profile as a tree: the folders of the game with what the mods
//! put into them, or the mods with the files each of them brings.

use super::{BTreeMap, ContentCategory, ContentEntry, FolderLoaderPriorities, file_name};
use crate::planning::LoaderFolders;
use std::collections::BTreeSet;

/// So many lines are open by themselves: about what fits on a page.
const OPEN_LINES: usize = 30;

/// So many of them where only a part of the files is wanted, which is to be seen.
const FOUND_LINES: usize = 400;

/// What the files stand below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FileOrder
{
    /// The folders of the game they go to.
    #[default]
    Folders,
    /// The mods that bring them.
    Mods,
}

/// Which files of a profile are listed, and below what.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FileWish
{
    pub(crate) category: Option<ContentCategory>,
    /// A part of a path, or of the name of a mod.
    pub(crate) search: String,
    pub(crate) only_shared: bool,
    pub(crate) order: FileOrder,
    /// Set where the folders of a loader are to stand in the order of these.
    pub(crate) priorities: Option<FolderLoaderPriorities>,
}

impl FileWish
{
    /// Whether somebody looks for files, instead of looking them all over.
    pub(crate) fn is_narrowed(&self) -> bool
    {
        return self.only_shared || !self.search.trim().is_empty();
    }

    /// The places in `entries` of the files that are wanted.
    pub(crate) fn places(&self, entries: &[ContentEntry], names: &BTreeMap<String, String>) -> Vec<usize>
    {
        let search = self.search.trim().to_lowercase();
        let is_of = |id: &String| {
            return id.to_lowercase().contains(&search) || names.get(id).is_some_and(|name| return name.to_lowercase().contains(&search));
        };
        // Asked once for each mod, and not for each of its files.
        let found_mods: BTreeSet<&String> = entries.iter().flat_map(|entry| return &entry.providers).collect();
        let found_mods: BTreeSet<&String> = found_mods.into_iter().filter(|id| return is_of(id)).collect();
        return entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| return self.category.as_ref().is_none_or(|category| return entry.category == *category))
            .filter(|(_, entry)| return !self.only_shared || entry.is_conflict())
            .filter(|(_, entry)| {
                return search.is_empty()
                    || entry.target.to_lowercase().contains(&search)
                    || entry.providers.iter().any(|id| return found_mods.contains(id));
            })
            .map(|(place, _)| return place)
            .collect();
    }
}

/// A folder or a mod, with what of the listed files is in it.
#[derive(Debug, Default)]
pub(crate) struct Branch
{
    /// Tells it from every other of the tree.
    pub(crate) key: String,
    /// The name of the folder, or the id of the mod. A folder with nothing in it
    /// but one other folder is told together with that one: `update/common`.
    pub(crate) name: String,
    /// The folder below that of the game, as the files in it have it.
    pub(crate) path: String,
    pub(crate) is_mod: bool,
    /// The number that the loader of the game goes by, for a folder it reads as a mod.
    pub(crate) priority: Option<i32>,
    pub(crate) branches: Vec<Branch>,
    /// The files right in it, by their places in the index.
    pub(crate) files: Vec<usize>,
    /// How many files are in it and in all below it.
    pub(crate) count: usize,
    /// How many of these several mods bring.
    pub(crate) shared: usize,
    /// The mods whose files these are, the one with most of them first.
    pub(crate) mods: Vec<(String, usize)>,
    /// Of which kinds these files are, the one with most of them first.
    pub(crate) kinds: Vec<(ContentCategory, usize)>,
    /// Whether the files right in it are of several kinds.
    pub(crate) has_kinds: bool,
}

impl Branch
{
    /// The lines that come to light when it is opened.
    fn lines(&self) -> usize
    {
        return self.branches.len().saturating_add(self.files.len());
    }
}

/// A line of the list.
#[derive(Debug)]
pub(crate) enum TreeRow<'a>
{
    /// A folder or a mod, and what it is right in.
    Branch { branch: &'a Branch, depth: usize, is_open: bool, within: &'a Branch },
    /// A file by its place in the index, what it is right in, and the mod it
    /// stands below in a list by mods.
    File { place: usize, depth: usize, within: &'a Branch, of_mod: Option<&'a str> },
}

/// The files that were wanted, as they are listed.
#[derive(Debug)]
pub(crate) struct ListedFiles
{
    pub(crate) wish: FileWish,
    /// The files that fit it, by their places in the index.
    pub(crate) places: Vec<usize>,
    root: Branch,
    /// What stands open until somebody folds it.
    open: BTreeSet<String>,
    /// What was opened and closed while only a part of the files is listed.
    folds: BTreeMap<String, bool>,
}

impl ListedFiles
{
    /// `order` has the ids of the mods as they load, for a list by mods, and
    /// `loader` the folders of the game's loader, where the wish has its priorities.
    pub(crate) fn of(
        wish: FileWish,
        entries: &[ContentEntry],
        names: &BTreeMap<String, String>,
        order: &[String],
        loader: Option<&LoaderFolders>,
    ) -> Self
    {
        let places = wish.places(entries, names);
        let loaded = loader.zip(wish.priorities.as_ref()).map(|(folders, priorities)| {
            let targets = places.iter().filter_map(|place| return entries.get(*place)).map(|entry| return entry.target.as_str());
            return Loaded { mods: folders.mod_folders_of_files(targets), folders, priorities };
        });
        let files = Files { entries, loaded };
        let root = match wish.order
        {
            FileOrder::Folders => Folder::of(entries, &places).into_branch(["", ""], &files),
            FileOrder::Mods => by_mods(&files, &places, order),
        };
        let room = match (wish.is_narrowed(), wish.order)
        {
            (true, _) => FOUND_LINES,
            // The mods stand below each other first, to be compared.
            (false, FileOrder::Mods) => 0,
            (false, _) => OPEN_LINES,
        };
        let open = opened_first(&root, room);
        return Self { wish, places, root, open, folds: BTreeMap::new() };
    }

    /// Whether several mods bring one of these files.
    pub(crate) fn has_shared(&self) -> bool
    {
        return self.root.shared > 0;
    }

    /// The lines of the list. `kept` is what somebody folded in the whole list.
    pub(crate) fn rows(&self, kept: &BTreeMap<String, bool>) -> Vec<TreeRow<'_>>
    {
        let folds = if self.wish.is_narrowed() { &self.folds } else { kept };
        let is_open = |branch: &Branch| return folds.get(&branch.key).copied().unwrap_or_else(|| return self.open.contains(&branch.key));
        let mut rows = Vec::new();
        add_rows(&self.root, (0, None), &is_open, &mut rows);
        return rows;
    }

    /// Opens or closes the branch with this key. What is folded among found files
    /// does not fold the whole list.
    pub(crate) fn fold(&mut self, kept: &mut BTreeMap<String, bool>, key: String, is_open: bool)
    {
        let folds = if self.wish.is_narrowed() { &mut self.folds } else { kept };
        folds.insert(key, is_open);
    }

    /// Opens or closes every branch.
    pub(crate) fn fold_all(&mut self, kept: &mut BTreeMap<String, bool>, is_open: bool)
    {
        let mut keys = Vec::new();
        add_keys(&self.root, &mut keys);
        for key in keys
        {
            self.fold(kept, key, is_open);
        }
    }
}

fn add_rows<'a>(within: &'a Branch, (depth, of_mod): (usize, Option<&'a str>), is_open: &impl Fn(&Branch) -> bool, rows: &mut Vec<TreeRow<'a>>)
{
    for branch in &within.branches
    {
        let is_open_here = is_open(branch);
        rows.push(TreeRow::Branch { branch, depth, is_open: is_open_here, within });
        if is_open_here
        {
            let of_mod = if branch.is_mod { Some(branch.name.as_str()) } else { of_mod };
            add_rows(branch, (depth.saturating_add(1), of_mod), is_open, rows);
        }
    }
    rows.extend(within.files.iter().map(|place| return TreeRow::File { place: *place, depth, within, of_mod }));
}

fn add_keys(within: &Branch, keys: &mut Vec<String>)
{
    for branch in &within.branches
    {
        keys.push(branch.key.clone());
        add_keys(branch, keys);
    }
}

/// What stands open by itself: level by level, while the list has no more lines
/// than `room`. What several mods have files in comes first, then what is short.
fn opened_first(root: &Branch, room: usize) -> BTreeSet<String>
{
    let mut open = BTreeSet::new();
    // What stands alone has nothing to be looked over beside it.
    let mut top = root;
    while let ([only], []) = (top.branches.as_slice(), top.files.as_slice())
    {
        open.insert(only.key.clone());
        top = only;
    }
    let mut listed = top.lines();
    let mut level: Vec<&Branch> = top.branches.iter().collect();
    while !level.is_empty()
    {
        level.sort_by_key(|branch| return (branch.shared == 0, branch.lines()));
        let mut below = Vec::new();
        for branch in level
        {
            let longer = listed.saturating_add(branch.lines());
            if longer <= room
            {
                listed = longer;
                open.insert(branch.key.clone());
                below.extend(&branch.branches);
            }
        }
        level = below;
    }
    return open;
}

/// The folders that the loader of the game reads as a mod each.
struct Loaded<'a>
{
    folders: &'a LoaderFolders,
    mods: BTreeSet<String>,
    priorities: &'a FolderLoaderPriorities,
}

/// What the branches are made from.
struct Files<'a>
{
    entries: &'a [ContentEntry],
    loaded: Option<Loaded<'a>>,
}

impl Files<'_>
{
    /// The priority of the mod whose folder this path is, or lies in.
    fn priority_of(&self, path: &str) -> Option<i32>
    {
        let loaded = self.loaded.as_ref()?;
        let below = loaded.folders.below(path)?;
        let folder = below.split_once('/').map_or(below, |(folder, _)| return folder);
        return loaded.mods.contains(folder).then(|| return loaded.priorities.for_folder(folder));
    }
}

/// A folder while the files are put into it.
#[derive(Default)]
struct Folder
{
    name: String,
    /// By their names in small letters: the game does not tell `Data` from `data`.
    folders: BTreeMap<String, Folder>,
    files: Vec<usize>,
}

impl Folder
{
    fn of(entries: &[ContentEntry], places: &[usize]) -> Self
    {
        let mut root = Self::default();
        for (place, entry) in places.iter().filter_map(|place| return entries.get(*place).map(|entry| return (*place, entry)))
        {
            let folders = entry.target.rsplit_once('/').map_or("", |(folders, _)| return folders);
            let mut folder = &mut root;
            for name in folders.split('/').filter(|name| return !name.is_empty())
            {
                folder = folder.folders.entry(name.to_lowercase()).or_default();
                if folder.name.is_empty()
                {
                    folder.name = name.to_string();
                }
            }
            folder.files.push(place);
        }
        return root;
    }

    /// `owner` is what the whole tree stands below, and `above` the path of the
    /// folder that this one is in.
    fn into_branch(self, [owner, above]: [&str; 2], from: &Files<'_>) -> Branch
    {
        let mut name = self.name;
        let (mut folders, mut files) = (self.folders, self.files);
        // The root stays by itself, whatever is in it.
        while !name.is_empty() && files.is_empty() && folders.len() == 1
        {
            let Some((_, only)) = folders.pop_first() else
            {
                break;
            };
            name = format!("{name}/{}", only.name);
            (folders, files) = (only.folders, only.files);
        }
        let path = if above.is_empty() { name.clone() } else { format!("{above}/{name}") };
        let mut branches: Vec<Branch> = folders.into_values().map(|folder| return folder.into_branch([owner, &path], from)).collect();
        // As the loader takes them: what comes later wins, as in the list of the mods.
        branches.sort_by_key(|branch| return (branch.priority.is_none(), branch.priority));
        let name_of = |place: &usize| return from.entries.get(*place).map(|entry| return file_name(&entry.target).to_lowercase());
        files.sort_by_cached_key(name_of);
        let key = format!("{owner}/{}", path.to_lowercase());
        let priority = from.priority_of(&path).filter(|_| return from.priority_of(above).is_none());
        return counted(Branch { key, name, path, priority, branches, files, ..Branch::default() }, from.entries);
    }
}

/// The branch with the figures of what is in it.
fn counted(mut branch: Branch, entries: &[ContentEntry]) -> Branch
{
    let files: Vec<&ContentEntry> = branch.files.iter().filter_map(|place| return entries.get(*place)).collect();
    branch.count = branch.branches.iter().fold(files.len(), |count, inner| return count.saturating_add(inner.count));
    let shared = files.iter().filter(|entry| return entry.is_conflict()).count();
    branch.shared = branch.branches.iter().fold(shared, |count, inner| return count.saturating_add(inner.shared));
    branch.has_kinds = files.iter().zip(files.iter().skip(1)).any(|(file, next)| return file.category != next.category);
    let winners = files.iter().filter_map(|entry| return entry.deployed_winner()).map(|id| return (id.to_string(), 1));
    branch.mods = most_first(winners.chain(branch.branches.iter().flat_map(|inner| return inner.mods.iter().cloned())));
    let kinds = files.iter().map(|entry| return (entry.category.clone(), 1));
    branch.kinds = most_first(kinds.chain(branch.branches.iter().flat_map(|inner| return inner.kinds.iter().cloned())));
    return branch;
}

/// Each name once with its whole count, the one with most first.
fn most_first<Name: Ord>(counts: impl Iterator<Item = (Name, usize)>) -> Vec<(Name, usize)>
{
    let mut summed: BTreeMap<Name, usize> = BTreeMap::new();
    for (name, count) in counts
    {
        let known = summed.entry(name).or_default();
        *known = known.saturating_add(count);
    }
    let mut summed: Vec<(Name, usize)> = summed.into_iter().collect();
    summed.sort_by(|(_, count), (_, other)| return other.cmp(count));
    return summed;
}

/// The mods as they load, each with the folders of what it brings.
fn by_mods(from: &Files<'_>, places: &[usize], order: &[String]) -> Branch
{
    let entries = from.entries;
    let mut brought: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (place, entry) in places.iter().filter_map(|place| return entries.get(*place).map(|entry| return (*place, entry)))
    {
        for id in &entry.providers
        {
            brought.entry(id).or_default().push(place);
        }
    }
    let mut mods: Vec<(&str, Vec<usize>)> = brought.into_iter().collect();
    mods.sort_by_key(|(id, _)| return order.iter().position(|known| return known == id).unwrap_or(usize::MAX));
    let branches = mods
        .into_iter()
        .map(|(id, files)| {
            let key = format!("mod:{id}");
            let of_mod = Folder::of(entries, &files).into_branch([&key, ""], from);
            return Branch { key, name: id.to_string(), is_mod: true, ..of_mod };
        })
        .collect();
    return counted(Branch { branches, ..Branch::default() }, entries);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    fn entry(target: &str, providers: &[&str]) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::parse("data").fixture("a category id"),
            providers: providers.iter().map(|id| return (*id).to_string()).collect(),
            claims: Vec::new(),
        };
    }

    fn sample() -> Vec<ContentEntry>
    {
        return vec![
            entry("loader.dll", &["base"]),
            entry("update/common/data/handling.dat", &["base", "cars"]),
            entry("update/common/Data/maps/city.ipl", &["cars"]),
            entry("update/common/data/maps/airport.ipl", &["base"]),
            entry("plugins/fix.asi", &["base"]),
        ];
    }

    fn told(listed: &ListedFiles, entries: &[ContentEntry], kept: &BTreeMap<String, bool>) -> Vec<String>
    {
        return listed
            .rows(kept)
            .iter()
            .map(|row| {
                return match row
                {
                    TreeRow::Branch { branch, depth, is_open, .. } => {
                        let mark = if *is_open { "-" } else { "+" };
                        format!("{}{mark} {} {} {}", "  ".repeat(*depth), branch.name, branch.count, branch.shared)
                    }
                    TreeRow::File { place, depth, .. } => {
                        let name = entries.get(*place).map_or("", |entry| return file_name(&entry.target));
                        format!("{}{name}", "  ".repeat(*depth))
                    }
                };
            })
            .collect();
    }

    fn listed(wish: FileWish, entries: &[ContentEntry]) -> ListedFiles
    {
        let names = BTreeMap::from([("cars".to_string(), "Better Cars".to_string())]);
        return ListedFiles::of(wish, entries, &names, &["cars".to_string(), "base".to_string()], None);
    }

    #[test]
    fn a_folder_with_one_folder_in_it_is_told_with_it_and_case_makes_no_other_folder()
    {
        let entries = sample();
        let files = listed(FileWish::default(), &entries);
        let expected = [
            "- plugins 1 0", "  fix.asi", "- update/common/data 3 1", "  - maps 2 0", "    airport.ipl", "    city.ipl", "  handling.dat", "loader.dll",
        ];
        assert_eq!(told(&files, &entries, &BTreeMap::new()), expected);
        assert_eq!((files.places.len(), files.root.count), (5, 5));
    }

    #[test]
    fn the_mods_of_a_folder_are_those_whose_files_stay_there()
    {
        let entries = sample();
        let files = listed(FileWish::default(), &entries);
        let mods = [("base".to_string(), 3), ("cars".to_string(), 2)];
        assert_eq!(files.root.mods, mods, "the shared file counts for the mod that wins it");
    }

    #[test]
    fn the_mods_stand_closed_in_their_order_with_all_they_bring()
    {
        let entries = sample();
        let files = listed(FileWish { order: FileOrder::Mods, ..FileWish::default() }, &entries);
        assert_eq!(told(&files, &entries, &BTreeMap::new()), ["+ cars 2 1", "+ base 4 1"]);
        let kept = BTreeMap::from([("mod:cars".to_string(), true)]);
        let expected = ["- cars 2 1", "  + update/common/data 2 1", "+ base 4 1"];
        assert_eq!(told(&files, &entries, &kept), expected);
    }

    #[test]
    fn a_search_finds_paths_and_mods_and_opens_what_it_found()
    {
        let entries = sample();
        let wish = |search: &str| return FileWish { search: search.to_string(), ..FileWish::default() };
        let kept = BTreeMap::from([("/update/common/data/maps".to_string(), false)]);
        let found = listed(wish("AIRPORT"), &entries);
        assert_eq!(told(&found, &entries, &kept), ["- update/common/data/maps 1 0", "  airport.ipl"], "a fold of the whole list hides nothing that was found");
        assert_eq!(listed(wish("better"), &entries).places.len(), 2, "the name of a mod finds its files");
        let shared = FileWish { only_shared: true, ..FileWish::default() };
        assert_eq!(told(&listed(shared, &entries), &entries, &kept), ["- update/common/data 1 1", "  handling.dat"]);
    }

    #[test]
    fn folding_among_found_files_leaves_the_whole_list_alone()
    {
        let entries = sample();
        let mut kept = BTreeMap::new();
        let mut found = listed(FileWish { search: "ipl".to_string(), ..FileWish::default() }, &entries);
        found.fold(&mut kept, "/update/common/data/maps".to_string(), false);
        assert_eq!(told(&found, &entries, &kept), ["+ update/common/Data/maps 2 0"]);
        assert!(kept.is_empty());
        let mut whole = listed(FileWish::default(), &entries);
        whole.fold_all(&mut kept, false);
        assert_eq!(told(&whole, &entries, &kept), ["+ plugins 1 0", "+ update/common/data 3 1", "loader.dll"]);
    }

    #[test]
    fn a_long_folder_waits_closed_and_a_shared_one_opens_first()
    {
        let mut entries: Vec<ContentEntry> = (0..60).map(|number| return entry(&format!("long/{number}.txd"), &["base"])).collect();
        entries.extend((0..20).map(|number| return entry(&format!("plain/{number}.txd"), &["base"])));
        entries.extend((0..25).map(|number| return entry(&format!("shared/{number}.txd"), &["base", "cars"])));
        let files = listed(FileWish::default(), &entries);
        let lines = told(&files, &entries, &BTreeMap::new());
        assert_eq!(lines.first().map(String::as_str), Some("+ long 60 0"));
        assert!(lines.contains(&"+ plain 20 0".to_string()) && lines.contains(&"- shared 25 25".to_string()), "{lines:?}");
        entries.truncate(60);
        assert_eq!(told(&listed(FileWish::default(), &entries), &entries, &BTreeMap::new()).len(), 61, "the only folder there is stands open, however long it is");
    }
}
