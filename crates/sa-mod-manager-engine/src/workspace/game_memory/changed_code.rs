//! Which mods changed the program of the running game, and where two of them did so side by side.

use super::GameMemory;
use crate::game_launch::is_in_folder;
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, fs};
use crate::workspace::compat::mods_of_files;
use crate::workspace::read_active_profile;
use sa_mod_manager_live_memory::code_changes::{Change, changes};
use sa_mod_manager_live_memory::space::{Module, Space};
use sa_mod_manager_machine_code::reading::{Flow, Instruction, instructions};

/// Two mods that change code no further apart than this most likely change the same thing.
const SIDE_BY_SIDE: u64 = 16;

/// Who changed something.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Author
{
    /// A file in the folder of the game, and the mod of the active profile that it is from.
    OfGame { file: String, mod_id: Option<String> },
    /// A program beside the game: an overlay, a recorder, a driver.
    Outside { file: String },
    /// It leads into memory that no file stands in.
    Memory,
    /// It leads nowhere, so nothing tells who it was.
    Unknown,
}

impl Author
{
    /// What it is called in a list.
    #[must_use]
    pub fn name(&self) -> &str
    {
        return match self
        {
            Self::OfGame { file, .. } | Self::Outside { file } => file,
            Self::Memory => "memory without a file",
            Self::Unknown => "nobody to be seen",
        };
    }

    /// The mod it is from, when it is from one.
    #[must_use]
    pub fn mod_id(&self) -> Option<&str>
    {
        return match self
        {
            Self::OfGame { mod_id, .. } => mod_id.as_deref(),
            _ => None,
        };
    }

    /// Whether somebody means this one with `text`: a mod, a file, or a part of its name.
    #[must_use]
    pub fn is_meant_by(&self, text: &str) -> bool
    {
        let text = text.to_lowercase();
        return self.mod_id().is_some_and(|id| return id.to_lowercase() == text) || self.name().to_lowercase().contains(&text);
    }
}

/// One place that was changed.
#[derive(Clone, Debug)]
pub struct ChangedPlace
{
    pub change: Change,
    /// Its place as memory tools write it, `game.exe+0x1234`.
    pub place: String,
    /// The first instruction that stood there and that stands there now, when it is code.
    pub before: Option<String>,
    pub now: Option<String>,
    pub author: Author,
}

/// Two authors at one place of the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbours
{
    pub place: String,
    pub first: Author,
    pub second: Author,
}

/// What was changed in one program of the running game.
#[derive(Clone, Debug, Default)]
pub struct ChangedCode
{
    pub program: String,
    pub places: Vec<ChangedPlace>,
    pub neighbours: Vec<Neighbours>,
    /// The parts whose code is packed in the file, where only the jumps into other files are found.
    pub packed: Vec<String>,
}

impl ChangedCode
{
    /// How many places each one changed, the most first, and those that nobody is known for last.
    #[must_use]
    pub fn authors(&self) -> Vec<(&Author, usize)>
    {
        let mut counts: BTreeMap<&Author, usize> = BTreeMap::new();
        for place in &self.places
        {
            let count = counts.entry(&place.author).or_default();
            *count = count.saturating_add(1);
        }
        let mut authors: Vec<(&Author, usize)> = counts.into_iter().collect();
        let is_known = |author: &Author| return !matches!(author, Author::Memory | Author::Unknown);
        authors.sort_by_key(|(author, count)| return (!is_known(author), std::cmp::Reverse(*count)));
        return authors;
    }
}

impl GameMemory
{
    /// Compare the running program with its file. `name` is a file that the game loaded; without one it
    /// is the program itself.
    pub fn changed_code(&self, name: Option<&str>) -> Result<ChangedCode, AppError>
    {
        let modules = self.program.modules();
        let module = match name
        {
            Some(name) => self.program.module(name).ok_or_else(|| return AppError::Usage(format!("the game loaded no `{name}`")))?,
            None => modules.first().ok_or_else(|| return AppError::Tool("the game has no program".to_string()))?,
        };
        let file = fs::read(&module.path).map_err(|why| return AppError::Usage(format!("{}: {why}", module.path)))?;
        let found = changes(&self.program, module, &file).map_err(AppError::Usage)?;
        // Without a profile that can be read the files still have names.
        let mods = mods_of_files(&self.game_root, &read_active_profile(&self.game_root)).unwrap_or_default();
        let authors: Vec<Author> = modules.iter().map(|module| return author_of(module, &self.game_root, &mods)).collect();
        let first = |bytes: &[u8], at: u64| return instructions(bytes, at, self.program.width(), 1).pop();
        let places: Vec<ChangedPlace> = found.changes.into_iter().map(|change| {
            let author = match (change.module, change.leads_to)
            {
                (Some(index), _) => authors.get(index).cloned().unwrap_or(Author::Unknown),
                (None, Some(_)) => Author::Memory,
                (None, None) => Author::Unknown,
            };
            return ChangedPlace {
                place: self.program.name_of(change.at),
                before: change.before.as_ref().filter(|_| return change.is_code).and_then(|bytes| return first(bytes, change.at)).map(|one| return self.named(&one, one.target)),
                now: first(&change.now, change.at).filter(|_| return change.is_code).map(|one| {
                    let leads_to = change.leads_to.filter(|_| return matches!(one.flow, Flow::Jump | Flow::Call | Flow::Branch));
                    return self.named(&one, one.target.or(leads_to));
                }),
                author,
                change,
            };
        }).collect();
        return Ok(ChangedCode { program: module.name.clone(), neighbours: neighbours(&places), places, packed: found.packed });
    }

    /// An instruction with the place it leads to by its name, where that is in a file.
    fn named(&self, one: &Instruction, target: Option<u64>) -> String
    {
        let Some(target) = target.filter(|target| return self.program.modules().iter().any(|module| return module.holds(*target))) else
        {
            return one.text.clone();
        };
        let word = one.text.split_whitespace().next().unwrap_or_default();
        return format!("{word} {}", self.program.name_of(target));
    }
}

fn author_of(module: &Module, game_root: &Path, mods: &BTreeMap<String, String>) -> Author
{
    let path = PathBuf::from(&module.path);
    if !is_in_folder(&path, game_root)
    {
        return Author::Outside { file: module.name.clone() };
    }
    // The folder may be written in another way than the system does, but it is as long either way from its end.
    let depth = path.components().count().saturating_sub(game_root.components().count()).max(1);
    let parts: Vec<String> = path.components().rev().take(depth).map(|part| return part.as_os_str().to_string_lossy().into_owned()).collect();
    let file = parts.into_iter().rev().collect::<Vec<_>>().join("/");
    let mod_id = mods.get(&file.to_lowercase()).cloned();
    return Author::OfGame { file, mod_id };
}

/// Where two different files changed code right beside each other.
fn neighbours(places: &[ChangedPlace]) -> Vec<Neighbours>
{
    let is_known = |place: &&ChangedPlace| return place.change.is_code && matches!(place.author, Author::OfGame { .. } | Author::Outside { .. });
    let mut code: Vec<&ChangedPlace> = places.iter().filter(is_known).collect();
    code.sort_by_key(|place| return place.change.at);
    let pairs = code.iter().zip(code.iter().skip(1));
    let close = pairs.filter(|(first, second)| {
        return first.author != second.author && second.change.at.saturating_sub(first.change.end()) <= SIDE_BY_SIDE;
    });
    return close.map(|(first, second)| {
        return Neighbours { place: first.place.clone(), first: first.author.clone(), second: second.author.clone() };
    }).collect();
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn author(file: &str, mod_id: Option<&str>) -> Author
    {
        return Author::OfGame { file: file.to_string(), mod_id: mod_id.map(str::to_string) };
    }

    fn place(at: u64, length: usize, author: Author) -> ChangedPlace
    {
        let change = Change { at, before: None, now: vec![0x90; length], is_code: true, leads_to: None, module: None };
        return ChangedPlace { change, place: format!("game.exe+0x{at:X}"), before: None, now: None, author };
    }

    #[test]
    fn a_file_of_the_game_is_told_with_its_mod()
    {
        let mods = BTreeMap::from([("scripts/hook.asi".to_string(), "hook-pack".to_string())]);
        let module = |path: &str| return Module { name: "Hook.asi".to_string(), path: path.to_string(), base: 0, size: 1 };
        let of_mod = author_of(&module(r"C:\Games\One\scripts\Hook.asi"), Path::new(r"C:\Games\One"), &mods);
        assert_eq!(of_mod, author("scripts/Hook.asi", Some("hook-pack")));
        let by_hand = author_of(&module(r"C:\Games\One\Hook.asi"), Path::new(r"C:\Games\One"), &mods);
        assert_eq!(by_hand, author("Hook.asi", None));
        let beside = author_of(&module(r"C:\Games\One More\Hook.asi"), Path::new(r"C:\Games\One"), &mods);
        assert_eq!(beside, Author::Outside { file: "Hook.asi".to_string() });
    }

    #[test]
    fn two_mods_at_one_place_are_pointed_out()
    {
        let (one, two) = (author("one.asi", None), author("two.asi", None));
        let places = [
            place(0x100, 5, one.clone()), place(0x108, 5, two.clone()), place(0x200, 5, one.clone()), place(0x208, 5, one.clone()),
            place(0x300, 5, one.clone()), place(0x340, 5, two.clone()), place(0x400, 5, one.clone()), place(0x406, 5, Author::Unknown),
        ];
        let found = neighbours(&places);
        assert_eq!(found, [Neighbours { place: "game.exe+0x100".to_string(), first: one, second: two }]);
    }

    #[test]
    fn whoever_changed_the_most_comes_first_and_the_unknown_last()
    {
        let (one, two) = (author("one.asi", Some("pack")), author("two.asi", None));
        let places = vec![place(1, 1, Author::Unknown), place(2, 1, Author::Unknown), place(3, 1, Author::Unknown), place(4, 1, one.clone()), place(5, 1, two.clone()), place(6, 1, two.clone())];
        let code = ChangedCode { places, ..ChangedCode::default() };
        assert_eq!(code.authors(), [(&two, 2), (&one, 1), (&Author::Unknown, 3)]);
        assert!(one.is_meant_by("PACK") && one.is_meant_by("one") && !one.is_meant_by("two"));
    }
}
