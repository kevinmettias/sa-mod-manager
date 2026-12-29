//! What the Memory page shows of the running game: its table, kept up to date and held by a thread of
//! its own, the search for a value, and what was asked about one place.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use eframe::egui;
use crate::byte_editing::search::BytePattern;
use crate::byte_editing::values::{Endian, ValueKind, hex};
use crate::live_memory::listed::Asked;
use crate::live_memory::place::Place;
use crate::live_memory::pointer_search::{PointerMap, PointerOptions, still_leading};
use crate::live_memory::scan::group::{Member, find_group};
use crate::live_memory::scan::{Against, Area, Condition, Progress, Scan, Sought};
use crate::live_memory::script::starting::Wish;
use crate::live_memory::space::{Space, SpaceBytes};
use crate::live_memory::structure::{Likely, compared, members};
use crate::live_memory::system::pause::StandStill;
use crate::live_memory::system::trace::End;
use crate::live_memory::system::used_places::{UsedPlaces, used_places};
use crate::live_memory::system::watch::{Hit, Use, WatchOptions, watch};
use crate::machine_code::reading::{LONGEST, instructions, starts_before};
use crate::prelude::AppError;
use crate::workspace::game_memory::changed_code::{Author, ChangedCode};
use crate::workspace::game_memory::loaded_mods::LoadedMods;
use crate::workspace::game_memory::key_actions::{How, KeyAction};
use crate::workspace::game_memory::kept::{keep_ways, kept_ways, own_table};
use crate::workspace::game_memory::{GameMemory, Purpose, Run};

use super::own_thread::Job;

mod keeper;
mod listed;
mod things;
#[cfg(test)]
mod tests;

pub(crate) use self::listed::{FoundList, ListedMemory};
pub(crate) use self::things::{WatchedThings, shown_cell};
use self::listed::look_for_list;
pub(crate) use self::keeper::{Connection, Keeper, KeeperAsk, ShownEntry, ShownMemory, ShownRemembered};

/// Values that belong together are looked for in so many bytes.
const GROUP_BYTES: u64 = 256;
/// So many of the places that were found are listed.
pub(crate) const MOST_LISTED: usize = 200;

/// A place that a search found, with the text by which it is found again after a restart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FoundPlace
{
    pub(crate) at: u64,
    pub(crate) place: String,
}

/// Several values that stand close together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FoundGroup
{
    /// The place of the first of them.
    pub(crate) place: String,
    /// Each value with how far it is from there.
    pub(crate) values: Vec<(String, u64)>,
}

/// A search that was begun, between two of its steps.
pub(crate) struct OpenSearch
{
    run: Run,
    scan: Scan,
    /// The kind it is for, as an entry of the table has it.
    pub(crate) kind: String,
    pub(crate) count: u64,
    pub(crate) is_everything: bool,
    /// How many of its steps can be taken back.
    pub(crate) steps_back: usize,
    pub(crate) places: Vec<FoundPlace>,
}

/// What is asked about one place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PlaceSide
{
    /// What instructions write there.
    #[default]
    Writers,
    Readers,
    /// The places that the instruction there works on.
    WorksOn,
    /// What the game does from there on, instruction by instruction.
    Steps,
    /// What is around it, read as a structure.
    Around,
    /// The list of equal records that it is in.
    Listed,
    Code,
    /// All code that names it, whether it is run now or not.
    Named,
    /// The ways to it over pointers.
    Ways,
}

impl PlaceSide
{
    /// The game is stopped again and again for it, and has to come by the place.
    pub(crate) fn is_watch(self) -> bool
    {
        return matches!(self, Self::Writers | Self::Readers | Self::WorksOn | Self::Steps);
    }
}

/// The answer to it.
pub(crate) enum PlaceAnswer
{
    Hits(Vec<Hit>),
    /// A structure was read, to be compared with later.
    Remembered(u64, Vec<u8>),
    Lines(Vec<PlaceLine>),
    Ways(Vec<String>),
    Listed(Box<FoundList>),
}

/// A line about a place in the memory, and where it leads.
#[derive(Clone, Debug)]
pub(crate) struct PlaceLine
{
    pub(crate) text: String,
    pub(crate) hint: String,
    pub(crate) leads_to: Option<u64>,
}

/// The state of the page.
#[derive(Default)]
pub(crate) struct MemoryPanelState
{
    keeper: Option<Keeper>,
    pub(crate) table_search: String,
    /// What is typed for a search, and the kind it is for.
    pub(crate) search_text: String,
    pub(crate) search_kind: String,
    pub(crate) looks_at_code: bool,
    pub(crate) search: Option<OpenSearch>,
    pub(crate) searching: Option<Job<OpenSearch>>,
    /// The next look compares with the first one, and not with the last.
    pub(crate) against_first: bool,
    /// The game stands still while it is searched.
    pub(crate) searches_still: bool,
    /// Values that stand close together, and where.
    pub(crate) groups: Option<Vec<FoundGroup>>,
    grouping: Option<Job<Vec<FoundGroup>>>,
    /// A script for an instruction, on its way into the card for a new entry.
    scripting: Option<Job<String>>,
    /// The place that is asked about, as it was written.
    pub(crate) place: String,
    pub(crate) place_side: PlaceSide,
    /// Another structure, beside which the one at the place is shown.
    pub(crate) other_place: String,
    /// A structure as it was: where it is, and what was in it.
    pub(crate) remembered: Option<(u64, Vec<u8>)>,
    pub(crate) asking: Option<Job<PlaceAnswer>>,
    pub(crate) answer: Option<PlaceAnswer>,
    /// The list that is shown as a table, and the stretch that the thread copies for it.
    pub(crate) listed: Option<ListedMemory>,
    copying: Option<(u64, u64)>,
    /// The list of the game that is looked into, such as its people.
    pub(crate) things: WatchedThings,
    /// The place is asked about as soon as the game is known, for a picture, which cannot click.
    pub(crate) asks_at_once: bool,
    /// The same for the plugins that are loaded.
    pub(crate) looks_loaded_at_once: bool,
    /// Why something could not be done that was asked for on the page.
    pub(crate) refused: Option<AppError>,
    /// What mods changed in the program of the game, and whose changes are listed.
    pub(crate) comparing: Option<Job<ChangedCode>>,
    pub(crate) changed_code: Option<ChangedCode>,
    pub(crate) chosen_author: Option<Author>,
    /// Which plugins of the mods the game has loaded.
    pub(crate) asking_loaded: Option<Job<LoadedMods>>,
    pub(crate) loaded_mods: Option<LoadedMods>,
    /// The name for values that are to be remembered, and the group they are of.
    pub(crate) remember_as: String,
    pub(crate) remember_what: String,
    /// What a key is to do, while the key is not chosen yet.
    pub(crate) key_draft: Option<KeyDraft>,
    /// The entry that is being added by hand.
    pub(crate) draft: Option<EntryDraft>,
    /// The game whose table was looked at for keys.
    listens_for: Option<PathBuf>,
}

/// What a key is to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KeyDraft
{
    /// Change this entry by what is typed.
    Entry { id: String, name: String, how: How, value: String },
    /// Give a column of a list this value.
    List { list: String, name: String, within: Option<u32>, column: String, column_name: String, value: String, shown: String },
    TakeBack,
}

impl KeyDraft
{
    /// The same as a line of the table. Nothing while something is missing.
    pub(crate) fn line(&self) -> Option<String>
    {
        let action = match self
        {
            Self::Entry { id, how, value, .. } => KeyAction::Change { entry: id.clone(), how: *how, value: value.trim().to_string() },
            Self::List { list, within, column, value, .. } => KeyAction::ChangeList { list: list.clone(), within: within.map(f64::from), column: column.clone(), value: value.clone() },
            Self::TakeBack => KeyAction::TakeBack,
        };
        return KeyAction::parse(&action.line()).ok().filter(|parsed| return *parsed == action).map(|action| return action.line());
    }
}

/// What a key does, for a person: with the names of the table, and not with the words that name an entry there.
pub(crate) fn told_of_key(line: &str, shown: &ShownMemory) -> String
{
    let entry_name = |id: &str| return shown.rows.iter().find(|row| return row.entry.id == id).map_or_else(|| return id.to_string(), |row| return row.entry.name.clone());
    return match KeyAction::parse(line)
    {
        Ok(KeyAction::Turn(id)) =>
        {
            let is_script = shown.rows.iter().any(|row| return row.entry.id == id && row.entry.script.is_some());
            format!("{} {}", if is_script { "Switch" } else { "Hold" }, entry_name(&id))
        }
        Ok(KeyAction::Recall(id)) => format!("Put back {}", shown.remembered.iter().find(|one| return one.id == id).map_or(id.as_str(), |one| return one.name.as_str())),
        Ok(KeyAction::Change { entry, how, value }) =>
        {
            let name = entry_name(&entry);
            match how
            {
                How::To => format!("{name} becomes {value}"),
                How::More => format!("{value} more {name}"),
                How::Less => format!("{value} less {name}"),
            }
        }
        Ok(KeyAction::ChangeList { list, within, column, value }) =>
        {
            let known = shown.lists.iter().find(|known| return known.id == list);
            let of_list = known.map_or(list.as_str(), |known| return known.name.as_str());
            let entry = known.and_then(|known| return known.column(&column));
            let value = entry.and_then(|entry| return entry.choices.iter().find(|choice| return choice.value == value)).map_or(value.as_str(), |choice| return choice.name.as_str());
            let near = within.map(|most| return format!(" within {most} m")).unwrap_or_default();
            format!("{of_list}{near}: {} becomes {value}", entry.map_or(column.as_str(), |entry| return entry.name.as_str()))
        }
        Ok(KeyAction::TakeBack) => "Take the last change back".to_string(),
        Err(_) => line.to_string(),
    };
}

/// An entry as it is typed.
#[derive(Clone, Debug, Default)]
pub(crate) struct EntryDraft
{
    pub(crate) name: String,
    pub(crate) group: String,
    pub(crate) at: String,
    pub(crate) kind: String,
    pub(crate) script: Option<String>,
}

impl MemoryPanelState
{
    /// Listen for the keys of this game's table, also while the page was never opened.
    pub(crate) fn listen(&mut self, context: &egui::Context, root: &Path)
    {
        if self.listens_for.as_deref() == Some(root)
        {
            return;
        }
        let has_keys = own_table(root).is_ok_and(|own| return !own.keys.is_empty());
        if has_keys && self.keeper.as_ref().is_none_or(|keeper| return keeper.game_root() != root)
        {
            self.begin(context, root);
        }
        self.listens_for = Some(root.to_path_buf());
    }

    fn begin(&mut self, context: &egui::Context, root: &Path)
    {
        *self = Self {
            keeper: Some(Keeper::begin(context, root)),
            search_kind: if self.search_kind.is_empty() { "i32".to_string() } else { std::mem::take(&mut self.search_kind) },
            asks_at_once: self.asks_at_once,
            looks_loaded_at_once: self.looks_loaded_at_once,
            place: if self.asks_at_once { std::mem::take(&mut self.place) } else { String::new() },
            place_side: if self.asks_at_once { self.place_side } else { PlaceSide::default() },
            things: WatchedThings::of(self.things.list.take()),
            ..Self::default()
        };
    }

    /// Keep up with the game in this folder, and take in what was finished. Returns what went wrong.
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path) -> Option<AppError>
    {
        if self.keeper.as_ref().is_none_or(|keeper| return keeper.game_root() != root)
        {
            self.begin(context, root);
        }
        if let Some(keeper) = &self.keeper
        {
            keeper.is_watched();
        }
        let mut problem = self.keeper.as_ref().and_then(Keeper::take_problem).or_else(|| return self.refused.take());
        if let Some(done) = self.searching.as_ref().and_then(Job::take)
        {
            self.searching = None;
            match done
            {
                Ok(search) => {
                    if let (Some(keeper), Ok(kind)) = (&self.keeper, ValueKind::parse(&search.kind))
                    {
                        keeper.ask(KeeperAsk::Look { places: search.places.iter().map(|place| return place.at).collect(), kind });
                    }
                    self.search = Some(search);
                }
                Err(why) => problem = Some(why),
            }
        }
        if let Some(done) = self.asking.as_ref().and_then(Job::take)
        {
            self.asking = None;
            match done
            {
                Ok(PlaceAnswer::Remembered(at, bytes)) => self.remembered = Some((at, bytes)),
                Ok(PlaceAnswer::Listed(found)) => self.take_list(*found),
                Ok(answer) => self.answer = Some(answer),
                Err(why) => problem = Some(why),
            }
        }
        self.follow_list();
        let shown = self.shown();
        self.follow_things(&shown);
        if std::mem::take(&mut self.looks_loaded_at_once)
        {
            self.look_loaded(context);
        }
        if std::mem::take(&mut self.asks_at_once)
        {
            self.ask_about_place(context, false);
        }
        if let Some(done) = self.grouping.as_ref().and_then(Job::take)
        {
            self.grouping = None;
            match done
            {
                Ok(groups) => self.groups = Some(groups),
                Err(why) => problem = Some(why),
            }
        }
        if let Some(done) = self.scripting.as_ref().and_then(Job::take)
        {
            self.scripting = None;
            match done
            {
                Ok(script) => self.draft = Some(EntryDraft { script: Some(script), ..EntryDraft::default() }),
                Err(why) => problem = Some(why),
            }
        }
        if let Some(done) = self.comparing.as_ref().and_then(Job::take)
        {
            self.comparing = None;
            match done
            {
                Ok(code) => self.changed_code = Some(code),
                Err(why) => problem = Some(why),
            }
        }
        if let Some(done) = self.asking_loaded.as_ref().and_then(Job::take)
        {
            self.asking_loaded = None;
            match done
            {
                Ok(found) => self.loaded_mods = Some(found),
                Err(why) => problem = Some(why),
            }
        }
        return problem;
    }

    /// Whether it is not known yet how the game stands, or something is still looked for.
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.shown().connection == Connection::Unknown || self.searching.is_some() || self.asking.is_some() || self.comparing.is_some() || self.asking_loaded.is_some() || self.is_grouping();
    }

    pub(crate) fn is_grouping(&self) -> bool
    {
        return self.grouping.is_some();
    }

    pub(crate) fn shown(&self) -> ShownMemory
    {
        return self.keeper.as_ref().map(Keeper::shown).unwrap_or_default();
    }

    pub(crate) fn ask(&self, ask: KeeperAsk)
    {
        if let Some(keeper) = &self.keeper
        {
            keeper.ask(ask);
        }
    }

    fn game_root(&self) -> PathBuf
    {
        return self.keeper.as_ref().map(|keeper| return keeper.game_root().to_path_buf()).unwrap_or_default();
    }

    /// Begin a search, or go on with the one that is open.
    pub(crate) fn begin_search(&mut self, context: &egui::Context, text: &str, is_first: bool)
    {
        self.groups = None;
        let (root, text, kind) = (self.game_root(), text.to_string(), self.search_kind.clone());
        let is_still = self.searches_still;
        let against = if self.against_first { Against::First } else { Against::Last };
        let is_everywhere = self.looks_at_code;
        let open = if is_first { None } else { self.search.take() };
        if is_first
        {
            self.search = None;
        }
        self.searching = Some(Job::begin(context, move |progress| {
            let memory = GameMemory::open(&root, None, purpose_of_search(is_still))?;
            // It goes on when this is dropped, however the search ends.
            let _standing = is_still.then(|| return StandStill::of(&memory.program)).transpose().map_err(AppError::Usage)?;
            return match open
            {
                Some(open) => next_step(&memory, open, &text, against, progress),
                None => first_step(&memory, kind, &text, is_everywhere, progress),
            };
        }));
    }

    /// Look once for several values that stand close together, `i32:100 f32:50`.
    pub(crate) fn begin_group(&mut self, context: &egui::Context, texts: &str)
    {
        self.search = None;
        self.groups = None;
        let (root, texts, is_still) = (self.game_root(), texts.to_string(), self.searches_still);
        self.grouping = Some(Job::begin(context, move |progress| {
            let members: Vec<Member> = texts.split_whitespace().map(Member::parse).collect::<Result<_, _>>().map_err(AppError::Usage)?;
            let memory = GameMemory::open(&root, None, purpose_of_search(is_still))?;
            let _standing = is_still.then(|| return StandStill::of(&memory.program)).transpose().map_err(AppError::Usage)?;
            let found = find_group(&memory.program, &members, GROUP_BYTES, &Area::default(), progress).map_err(AppError::Usage)?;
            return Ok(found.iter().take(MOST_LISTED).map(|group| {
                let begin = group.at();
                let values = texts.split_whitespace().zip(&group.places).map(|(text, at)| return (text.to_string(), at.saturating_sub(begin)));
                return FoundGroup { place: Place::of(&memory.program, begin).to_string(), values: values.collect() };
            }).collect());
        }));
    }

    /// Whether what is typed names several values with their kinds.
    pub(crate) fn is_group_typed(&self) -> bool
    {
        let mut texts = self.search_text.split_whitespace();
        return self.search_text.split_whitespace().count() > 1 && texts.all(|text| return text.contains(':'));
    }

    /// Take the last step of the search back.
    pub(crate) fn step_back(&mut self, context: &egui::Context)
    {
        let Some(mut open) = self.search.take() else
        {
            return;
        };
        let root = self.game_root();
        self.searching = Some(Job::begin(context, move |_| {
            let memory = GameMemory::open(&root, None, Purpose::Look)?;
            open.scan.back();
            return Ok(opened(&memory, open.scan, open.kind));
        }));
    }

    /// Make a script for the instruction at the place, which the card for a new entry shows then.
    pub(crate) fn make_script(&mut self, context: &egui::Context, wish: Wish)
    {
        let (root, place) = (self.game_root(), self.place.clone());
        self.scripting = Some(Job::begin(context, move |_| {
            let memory = GameMemory::open(&root, None, Purpose::Look)?;
            return memory.starting_script(memory.place(&place)?, wish);
        }));
    }

    /// Look which plugins of the mods the game has loaded.
    pub(crate) fn look_loaded(&mut self, context: &egui::Context)
    {
        let root = self.game_root();
        self.loaded_mods = None;
        self.asking_loaded = Some(Job::begin(context, move |_| return Ok(GameMemory::open(&root, None, Purpose::Look)?.loaded_mods())));
    }

    /// Compare the running program with its file.
    pub(crate) fn compare(&mut self, context: &egui::Context)
    {
        let root = self.game_root();
        self.changed_code = None;
        self.chosen_author = None;
        self.comparing = Some(Job::begin(context, move |_| return GameMemory::open(&root, None, Purpose::Look)?.changed_code(None)));
    }

    /// Keep the structure at the place as it is now.
    pub(crate) fn remember_structure(&mut self, context: &egui::Context)
    {
        let (root, place) = (self.game_root(), self.place.clone());
        self.answer = None;
        self.asking = Some(Job::begin(context, move |_| {
            let memory = GameMemory::open(&root, None, Purpose::Look)?;
            let at = memory.place(&place)?;
            let bytes = memory.program.bytes(at, STRUCTURE_BYTES).ok_or_else(|| return AppError::Usage(format!("the game has nothing for some of the {STRUCTURE_BYTES} bytes there")))?;
            return Ok(PlaceAnswer::Remembered(at, bytes));
        }));
    }

    /// List what changed in the structure that was kept, or what is different in another one.
    pub(crate) fn compare_structure(&mut self, context: &egui::Context, is_since: bool)
    {
        let (root, place, other) = (self.game_root(), self.place.clone(), self.other_place.clone());
        let remembered = self.remembered.clone().filter(|_| return is_since);
        self.answer = None;
        self.asking = Some(Job::begin(context, move |_| {
            let memory = GameMemory::open(&root, None, Purpose::Look)?;
            let (at, bytes) = match remembered
            {
                Some(remembered) => remembered,
                None => {
                    let other = memory.place(&other)?;
                    let bytes = memory.program.bytes(other, STRUCTURE_BYTES);
                    (memory.place(&place)?, bytes.ok_or_else(|| return AppError::Usage(format!("the game has nothing for some of the {STRUCTURE_BYTES} bytes at the other place")))?)
                }
            };
            return Ok(PlaceAnswer::Lines(differences(&memory, at, &bytes)));
        }));
    }

    /// Find out what is asked about the place.
    pub(crate) fn ask_about_place(&mut self, context: &egui::Context, is_again: bool)
    {
        let (root, place, side) = (self.game_root(), self.place.clone(), self.place_side);
        self.answer = None;
        self.listed = None;
        self.asking = Some(Job::begin(context, move |progress| return about_place(&root, &place, side, is_again, progress)));
    }
}

fn sought(kind: ValueKind, text: &str) -> Result<(Sought, Condition), String>
{
    return match kind
    {
        ValueKind::Number(kind, _) => Ok((Sought::Number(kind), Condition::parse(kind, text)?)),
        ValueKind::Bytes => Ok((Sought::Pattern(BytePattern::parse(text)?), Condition::Unknown)),
        ValueKind::Text(_) => Ok((Sought::Pattern(BytePattern::exact(&kind.encode(text)?)), Condition::Unknown)),
    };
}

fn first_step(memory: &GameMemory, kind: String, text: &str, is_everywhere: bool, progress: &Progress) -> Result<OpenSearch, AppError>
{
    let (sought, condition) = ValueKind::parse(&kind).and_then(|kind| return sought(kind, text)).map_err(AppError::Usage)?;
    let area = Area { is_only_writable: !is_everywhere, has_mapped: is_everywhere, ..Area::default() };
    let scan = Scan::first(&memory.program, sought, &condition, &area, progress).map_err(AppError::Usage)?;
    return Ok(opened(memory, scan, kind));
}

/// A game that is to stand still has to be one that may be changed.
fn purpose_of_search(is_still: bool) -> Purpose
{
    return if is_still { Purpose::Change } else { Purpose::Look };
}

fn next_step(memory: &GameMemory, open: OpenSearch, text: &str, against: Against, progress: &Progress) -> Result<OpenSearch, AppError>
{
    if open.run != memory.run
    {
        return Err(AppError::Usage("the game was started anew since this search was begun; begin it again".to_string()));
    }
    let OpenSearch { mut scan, kind, .. } = open;
    let condition = match scan.sought()
    {
        Sought::Number(kind) => Condition::parse(*kind, text).map_err(AppError::Usage)?,
        Sought::Pattern(_) => Condition::Unchanged,
    };
    scan.again(&memory.program, &condition, against, progress).map_err(AppError::Usage)?;
    return Ok(opened(memory, scan, kind));
}

fn opened(memory: &GameMemory, scan: Scan, kind: String) -> OpenSearch
{
    let places = scan.places(MOST_LISTED).iter().map(|found| {
        return FoundPlace { at: found.at, place: Place::of(&memory.program, found.at).to_string() };
    });
    return OpenSearch { run: memory.run, count: scan.count(), is_everything: scan.is_everything(), steps_back: scan.steps_back(), places: places.collect(), scan, kind };
}

/// So long instructions are waited for that use a place.
const WATCHED_FOR: Duration = Duration::from_secs(60);
const LINES_OF_CODE: usize = 40;
const MOST_STEPS: usize = 500;
const LINES_BEFORE: usize = 12;
const STRUCTURE_BYTES: usize = 0x200;

fn about_place(root: &Path, place: &str, side: PlaceSide, is_again: bool, progress: &Progress) -> Result<PlaceAnswer, AppError>
{
    let memory = GameMemory::open(root, None, if side.is_watch() { Purpose::Change } else { Purpose::Look })?;
    let at = memory.place(place)?;
    return match side
    {
        PlaceSide::Writers | PlaceSide::Readers => {
            let purpose = if side == PlaceSide::Writers { Use::Write } else { Use::Access };
            let options = WatchOptions { place: at, length: 4, purpose, most_time: WATCHED_FOR };
            let is_stopped: &AtomicBool = &progress.is_cancelled;
            watch(&memory.program, &options, is_stopped, &|_| return false).map(PlaceAnswer::Hits).map_err(AppError::Usage)
        }
        PlaceSide::WorksOn => works_on(&memory, at, &progress.is_cancelled).map(PlaceAnswer::Lines),
        PlaceSide::Steps => steps(&memory, at, &progress.is_cancelled).map(PlaceAnswer::Lines),
        PlaceSide::Around => Ok(PlaceAnswer::Lines(around(&memory, at))),
        PlaceSide::Listed => look_for_list(&memory, at, Asked::Around(None)),
        PlaceSide::Code => Ok(PlaceAnswer::Lines(code(&memory, at))),
        PlaceSide::Named => Ok(PlaceAnswer::Lines(memory.uses_of(at).into_iter().map(|used| {
            return PlaceLine { text: format!("{:<24} {}", memory.program.name_of(used.at), used.text), hint: String::new(), leads_to: Some(used.at) };
        }).collect())),
        PlaceSide::Ways => {
            let ways = if is_again
            {
                still_leading(&memory.program, &kept_ways(root)?, at)
            }
            else
            {
                PointerMap::of(&memory.program).ways_to(&memory.program, at, PointerOptions::default())
            };
            keep_ways(root, &ways)?;
            Ok(PlaceAnswer::Ways(ways.iter().map(ToString::to_string).collect()))
        }
    };
}

/// The places that an instruction works on, with what stands there and where the thing begins that it is a part of.
fn works_on(memory: &GameMemory, at: u64, is_stopped: &AtomicBool) -> Result<Vec<PlaceLine>, AppError>
{
    let used = used_places(&memory.program, at, WATCHED_FOR, is_stopped, &|_| return false).map_err(AppError::Usage)?;
    return Ok(used_lines(&used, &|at| return memory.program.name_of(at)));
}

/// A click leads to the beginning of the thing, which is where two of them are compared.
fn used_lines(used: &UsedPlaces, name_of: &dyn Fn(u64) -> String) -> Vec<PlaceLine>
{
    let head = PlaceLine { text: format!("{}   worked on {} of them", used.instruction, used.places.len()), hint: String::new(), leads_to: None };
    let places = used.places.iter().map(|one| {
        let thing = one.begins.map(|begins| return format!("   thing at {begins:X}")).unwrap_or_default();
        let registers: Vec<String> = one.registers.iter().map(|(name, value)| return format!("{name} = {value:X}")).collect();
        return PlaceLine { text: format!("{:>6}×  {}  {}{thing}", one.count, name_of(one.at), one.value), hint: registers.join("\n"), leads_to: one.begins.or(Some(one.at)) };
    });
    return std::iter::once(head).chain(places).collect();
}

/// Each instruction that is run from there on, with the registers that the one before it changed.
fn steps(memory: &GameMemory, at: u64, is_stopped: &AtomicBool) -> Result<Vec<PlaceLine>, AppError>
{
    let trace = memory.trace(at, MOST_STEPS, false, WATCHED_FOR, is_stopped)?;
    if trace.end == End::NeverThere
    {
        return Err(AppError::Usage("the game did not come to this place while it was watched".to_string()));
    }
    let before = std::iter::once(None).chain(trace.steps.iter().map(Some));
    return Ok(trace.steps.iter().zip(before).map(|(step, before)| {
        let registers: Vec<String> = step.registers.iter().map(|(name, value)| return format!("{name} = {value:X}")).collect();
        return PlaceLine { text: format!("{}  {}   {}", step.place, step.text, step.news_since(before)), hint: registers.join("\n"), leads_to: None };
    }).collect());
}

/// The members that differ, with what this one has and what the other has.
fn differences(memory: &GameMemory, at: u64, other: &[u8]) -> Vec<PlaceLine>
{
    let found = compared(&memory.program, at, other);
    let count = found.iter().filter(|one| return !one.is_same).count();
    let head = PlaceLine { text: format!("{count} of {} members differ: here, and there", found.len()), hint: memory.program.name_of(at), leads_to: None };
    let lines = found.into_iter().filter(|one| return !one.is_same).map(|one| {
        let place = at.saturating_add(one.member.offset);
        let text = format!("+{:03X}  {:<24} {}", one.member.offset, one.member.text, one.other.unwrap_or_default());
        return PlaceLine { text, hint: memory.program.name_of(place), leads_to: Some(place) };
    });
    return std::iter::once(head).chain(lines).collect();
}

fn around(memory: &GameMemory, at: u64) -> Vec<PlaceLine>
{
    let found = members(&memory.program, at, STRUCTURE_BYTES).into_iter().map(|member| {
        let (kind, leads_to) = match member.likely
        {
            Likely::Value(kind) => (kind.id(), None),
            Likely::Pointer(to) => ("pointer".to_string(), Some(to)),
        };
        let place = at.saturating_add(member.offset);
        return PlaceLine { text: format!("+{:03X}  {kind:<8} {}", member.offset, member.text), hint: memory.program.name_of(place), leads_to };
    });
    return found.collect();
}

fn code(memory: &GameMemory, at: u64) -> Vec<PlaceLine>
{
    let space = SpaceBytes(&memory.program);
    let width = memory.program.width();
    let back = u64::try_from(LINES_BEFORE.saturating_mul(LONGEST)).unwrap_or(0).min(at);
    use crate::byte_editing::source::ByteSource;
    let before = space.bytes(at.saturating_sub(back), usize::try_from(back).unwrap_or(0)).unwrap_or_default();
    let from = starts_before(&before, at, width, LINES_BEFORE).first().copied().unwrap_or(at);
    let bytes = space.bytes_up_to(from, LINES_OF_CODE.saturating_mul(LONGEST));
    let names = memory.named_code(at);
    let rows = instructions(&bytes, from, width, LINES_OF_CODE).into_iter().map(|row| {
        let mark = if row.at == at { '>' } else { ' ' };
        let meaning = names.meaning(&row).map(|words| return format!("   ; {words}")).unwrap_or_default();
        return PlaceLine {
            text: format!("{mark} {:<24} {}{meaning}", memory.program.name_of(row.at), row.text),
            hint: hex(&row.bytes),
            leads_to: row.target.or(row.memory),
        };
    });
    return rows.collect();
}

/// What stands at a place, as a kind of value.
fn value_at(memory: &GameMemory, at: u64, kind: ValueKind) -> Option<String>
{
    let ValueKind::Number(number, _) = kind else
    {
        return memory.program.bytes(at, kind.length().unwrap_or(16)).and_then(|bytes| return kind.show(&bytes));
    };
    return number.decode(&memory.program.bytes(at, number.length())?, Endian::Little).map(|number| return number.to_string());
}
