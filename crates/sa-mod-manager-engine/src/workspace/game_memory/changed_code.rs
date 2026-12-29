//! Which mods changed the program of the running game, and where two of them did so side by side.

use super::GameMemory;
use crate::game_launch::is_in_folder;
use crate::prelude::{AppError, BTreeMap, PathBuf, fs};
use crate::workspace::compat::mods_of_files;
use crate::workspace::cow::environment_root;
use crate::workspace::read_active_profile;
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, ValueKind};
use sa_mod_manager_live_memory::code_changes::{Change, Texts, changes};
use sa_mod_manager_live_memory::space::{Module, Space};
use sa_mod_manager_machine_code::reading::{Flow, Instruction, instructions};

/// Two mods that change code no further apart than this most likely change the same thing.
const SIDE_BY_SIDE: u64 = 16;
/// So large are the numbers with a point that games keep, without their sign.
const REAL: std::ops::Range<f64> = 1e-4..1e7;
/// So many bits a number of eight bytes has more than one of four.
const PLAIN_BITS: u32 = 29;
/// A whole number above this is more likely something else, such as a number with a point.
const MOST_OF_A_COUNT: u32 = 10_000_000;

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
    /// The first instruction that stood there and that stands there now, when it is code. The text or the
    /// numbers, where it is clear that they are some.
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
        let profile = read_active_profile(&self.game_root);
        let mods = mods_of_files(&self.game_root, &profile).unwrap_or_default();
        // Where the mods are put together in a folder of their own, the game runs from there.
        let homes = [environment_root(&self.game_root, &profile), self.game_root.clone()];
        let authors: Vec<Author> = modules.iter().map(|module| return author_of(module, &homes, &mods)).collect();
        let first = |bytes: &[u8], at: u64| return instructions(bytes, at, self.program.width(), 1).pop();
        let places: Vec<ChangedPlace> = found.changes.into_iter().map(|change| {
            let author = match (change.module, change.leads_to)
            {
                (Some(index), _) => authors.get(index).cloned().unwrap_or(Author::Unknown),
                (None, Some(_)) => Author::Memory,
                (None, None) => Author::Unknown,
            };
            if let Some(Texts { before, now }) = &change.texts
            {
                let (before, now) = (Some(format!("\"{before}\"")), Some(format!("\"{now}\"")));
                return ChangedPlace { place: self.program.name_of(change.at), before, now, author, change };
            }
            if let Some((before, now)) = change.before.as_ref().filter(|_| return !change.is_code && change.leads_to.is_none()).and_then(|before| return numbers(before, &change.now))
            {
                return ChangedPlace { place: self.program.name_of(change.at), before: Some(before), now: Some(now), author, change };
            }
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

/// Changed bytes as the numbers they are, before and now. Nothing where they can be read in more than one way.
fn numbers(before: &[u8], now: &[u8]) -> Option<(String, String)>
{
    let number = |kind: NumberKind| return ValueKind::Number(kind, Endian::Little);
    let is_real = |bytes: &[u8]| return bytes.first_chunk().is_some_and(|bytes| return REAL.contains(&f64::from(f32::from_le_bytes(*bytes)).abs()));
    let is_double = |bytes: &[u8]| return bytes.first_chunk().is_some_and(|bytes| return REAL.contains(&f64::from_le_bytes(*bytes).abs()));
    // One that was written as a number of four bytes ends in bits that are all zero.
    let is_plain_double = |bytes: &[u8]| return is_double(bytes) && bytes.first_chunk().is_some_and(|bytes| return u64::from_le_bytes(*bytes).trailing_zeros() >= PLAIN_BITS);
    let is_count = |bytes: &[u8]| return bytes.first_chunk().is_some_and(|bytes| return i32::from_le_bytes(*bytes).unsigned_abs() < MOST_OF_A_COUNT);
    let all = |bytes: &[u8], length: usize, is_one: &dyn Fn(&[u8]) -> bool| return !bytes.is_empty() && bytes.len().checked_rem(length) == Some(0) && bytes.chunks(length).all(is_one);
    let both = |length: usize, is_one: &dyn Fn(&[u8]) -> bool| return all(before, length, is_one) && all(now, length, is_one);
    let kind = if both(8, &is_plain_double)
    {
        number(NumberKind::F64)
    }
    else if both(4, &is_count)
    {
        number(NumberKind::I32)
    }
    else if both(4, &|bytes| return is_real(bytes) || bytes == [0; 4]) && !both(8, &is_double)
    {
        number(NumberKind::F32)
    }
    else
    {
        return None;
    };
    let is_long = kind == number(NumberKind::F64);
    // 1.45 of four bytes is 1.4500000476837158 in eight, which nobody wrote.
    let short = |text: String| return if is_long { text.parse::<f32>().map_or(text, |real| return real.to_string()) } else { text };
    let shown = |bytes: &[u8]| {
        let all: Option<Vec<String>> = bytes.chunks(if is_long { 8 } else { 4 }).map(|one| return kind.show(one).map(short)).collect();
        return all.map(|all| return all.join(", "));
    };
    return Some((shown(before)?, shown(now)?));
}

/// Whose file it is. `homes` are the folders the game may run from, the innermost first.
pub(super) fn author_of(module: &Module, homes: &[PathBuf], mods: &BTreeMap<String, String>) -> Author
{
    let path = PathBuf::from(&module.path);
    let Some(home) = homes.iter().find(|home| return is_in_folder(&path, home)) else
    {
        return Author::Outside { file: module.name.clone() };
    };
    // The folder may be written in another way than the system does, but it is as long either way from its end.
    let depth = path.components().count().saturating_sub(home.components().count()).max(1);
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
        let change = Change { at, before: None, now: vec![0x90; length], is_code: true, leads_to: None, module: None, texts: None };
        return ChangedPlace { change, place: format!("game.exe+0x{at:X}"), before: None, now: None, author };
    }

    #[test]
    fn a_file_of_the_game_is_told_with_its_mod()
    {
        let mods = BTreeMap::from([("scripts/hook.asi".to_string(), "hook-pack".to_string())]);
        let homes = [PathBuf::from(r"C:\Games\One\.manager\mine\root"), PathBuf::from(r"C:\Games\One")];
        let module = |path: &str| return Module { name: "Hook.asi".to_string(), path: path.to_string(), base: 0, size: 1 };
        let of_mod = author_of(&module(r"C:\Games\One\scripts\Hook.asi"), &homes, &mods);
        assert_eq!(of_mod, author("scripts/Hook.asi", Some("hook-pack")));
        let put_together = author_of(&module(r"C:\Games\One\.manager\mine\root\scripts\Hook.asi"), &homes, &mods);
        assert_eq!(put_together, of_mod);
        let by_hand = author_of(&module(r"C:\Games\One\Hook.asi"), &homes, &mods);
        assert_eq!(by_hand, author("Hook.asi", None));
        let beside = author_of(&module(r"C:\Games\One More\Hook.asi"), &homes, &mods);
        assert_eq!(beside, Author::Outside { file: "Hook.asi".to_string() });
    }

    #[test]
    fn numbers_are_told_only_where_it_is_clear_which_they_are()
    {
        let told = |before: &[u8], now: &[u8]| return numbers(before, now).map(|(before, now)| return format!("{before} > {now}"));
        let whole = |numbers: &[i32]| return numbers.iter().flat_map(|one| return one.to_le_bytes()).collect::<Vec<u8>>();
        let reals = |numbers: &[f32]| return numbers.iter().flat_map(|one| return one.to_le_bytes()).collect::<Vec<u8>>();
        assert_eq!(told(&whole(&[180, 180]), &whole(&[1080, -1])).as_deref(), Some("180, 180 > 1080, -1"));
        assert_eq!(told(&reals(&[1.5]), &reals(&[0.0])).as_deref(), Some("1.5 > 0"));
        assert_eq!(told(&f64::from(1.5f32).to_le_bytes(), &f64::from(1.45f32).to_le_bytes()).as_deref(), Some("1.5 > 1.45"));
        // Two numbers of four bytes or one of eight: nobody can say, so the bytes are shown.
        assert_eq!(told(&reals(&[1.1, 1.3]), &reals(&[1.7, 1.9])), None);
        assert_eq!(told(&[0x8A, 5, 2, 0xB8], &[0x7A, 0x63, 0x5E, 0x4C]), None);
        assert_eq!(told(&[1, 2, 3], &[1, 2, 4]), None);
        assert_eq!(told(&[], &[]), None);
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
