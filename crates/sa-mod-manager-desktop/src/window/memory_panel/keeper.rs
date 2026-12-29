//! The thread that keeps the table of the Memory page up to date and holds the values that are held. It
//! goes on holding while another page is open, and lets the game go when nobody looks and nothing is held.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use eframe::egui;
use crate::byte_editing::records::Change;
use crate::byte_editing::source::Copied;
use crate::byte_editing::values::ValueKind;
use crate::game_launch::is_program_running_as;
use crate::live_memory::hotkey::{Hotkey, KeysDown};
use crate::live_memory::listed::copy_from;
use crate::live_memory::space::Space;
use crate::live_memory::system::{keys, pause};
use crate::live_memory::table::{Entry, Hold, Holding, Reading};
use crate::live_memory::things::{Thing, Things};
use crate::prelude::AppError;
use crate::workspace::game_memory::kept::{OwnTable, keep_own_table, own_table};
use crate::workspace::game_memory::key_actions::KeyAction;
use crate::workspace::game_memory::remembered::{key_id, meant_entries};
use crate::workspace::game_memory::{GameMemory, Purpose, Run, game_programs, why_not};
use super::value_at;

/// Often enough that the game does not show the value it had in between.
const HOLD_EVERY: Duration = Duration::from_millis(30);
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How often it is seen whether the game has begun.
const TRY_EVERY: Duration = Duration::from_secs(2);
/// The page is not drawn any more when it was not for so long.
const UNWATCHED_AFTER: Duration = Duration::from_secs(3);

/// How the manager stands to the running game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Connection
{
    #[default]
    Unknown,
    NotRunning,
    /// Its memory is left alone, and why.
    Refused(String),
    Open
    {
        version: Option<String>,
        /// Why nothing is changed, when only looking is allowed.
        only_looking: Option<String>,
    },
}

/// One row of the table, with what is there now.
#[derive(Clone, Debug)]
pub(crate) struct ShownEntry
{
    pub(crate) entry: Entry,
    pub(crate) reading: Reading,
    pub(crate) is_on: bool,
    pub(crate) hold: Option<Hold>,
    /// The key that switches it while the game is played.
    pub(crate) key: Option<String>,
    /// The person added it, so it can be removed.
    pub(crate) is_own: bool,
}

/// What the page shows.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShownMemory
{
    pub(crate) connection: Connection,
    pub(crate) rows: Vec<ShownEntry>,
    /// How fast time goes for the game, where 1 is as usual.
    pub(crate) speed: Option<f64>,
    /// The game was let stand still from here.
    pub(crate) stands_still: bool,
    pub(crate) remembered: Vec<ShownRemembered>,
    /// The values at the places that a search found, in their order.
    pub(crate) looked_at: Vec<Option<String>>,
    /// The list that is shown as a table, as it is now.
    pub(crate) copied: Option<Arc<Copied>>,
    /// The change that can be taken back next.
    pub(crate) last_change: Option<String>,
    /// The lists that the packages know for this version of the game.
    pub(crate) lists: Arc<Vec<Things>>,
    /// What is in the one that is looked at.
    pub(crate) things: Option<Arc<SeenThings>>,
    /// The keys, each with the line that says what it does.
    pub(crate) keys: Vec<(String, String)>,
}

/// What a list of the game had in it at one moment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SeenThings
{
    /// The id of the list.
    pub(crate) list: String,
    /// There are none at the moment, and why.
    pub(crate) things: Result<Vec<Thing>, String>,
}

/// Values that were remembered together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShownRemembered
{
    pub(crate) id: String,
    pub(crate) name: String,
    /// What they are, each with the name of its entry.
    pub(crate) values: Vec<(String, String)>,
    /// The key that puts them back while the game is played.
    pub(crate) key: Option<String>,
}

/// What the page asks of the thread.
pub(crate) enum KeeperAsk
{
    Write { id: String, text: String },
    Hold { id: String, hold: Hold },
    Release(String),
    /// Remember the values of these entries or groups under a name.
    Remember { name: String, what: Vec<String> },
    PutBack(String),
    Forget(String),
    Speed(f64),
    /// Let the game stand still, or go on.
    Stand { is_still: bool },
    /// Give an entry a key, or take it away.
    Key { id: String, key: Option<String> },
    Switch { id: String, is_on: bool },
    Put(Entry),
    Remove(String),
    /// The table was changed on the disk.
    Reload,
    /// Show what is at these places.
    Look { places: Vec<u64>, kind: ValueKind },
    /// Copy this stretch again and again, from a place on and so many bytes, or none any more.
    Copy(Option<(u64, u64)>),
    /// Put these bytes at their places, which are those of one run of the game. `what` is said of it.
    WriteBytes { run: Run, what: String, changes: Vec<Change> },
    /// Take the last change back.
    TakeBack,
    /// Look into this list again and again, or into none any more.
    Watch(Option<String>),
    /// Let a column of these things say this. Each is named by its place in the list and in the memory.
    WriteThings { list: String, column: String, places: Vec<(u64, u64)>, text: String },
    /// Put the person who plays beside the thing at this place of the list.
    GoBeside { list: String, slot: u64 },
}

struct Shared
{
    shown: Mutex<ShownMemory>,
    problem: Mutex<Option<AppError>>,
    watched: Mutex<Instant>,
}

fn locked<Held>(mutex: &Mutex<Held>) -> MutexGuard<'_, Held>
{
    return mutex.lock().unwrap_or_else(PoisonError::into_inner);
}

pub(crate) struct Keeper
{
    root: PathBuf,
    asks: Sender<KeeperAsk>,
    shared: Arc<Shared>,
}

impl Keeper
{
    /// It ends when this is dropped, and with it every hold.
    pub(super) fn begin(context: &egui::Context, root: &Path) -> Self
    {
        let shared = Arc::new(Shared { shown: Mutex::default(), problem: Mutex::default(), watched: Mutex::new(Instant::now()) });
        let (asks, asked) = channel();
        let mut work = Work {
            root: root.to_path_buf(),
            context: context.clone(),
            shared: Arc::clone(&shared),
            connection: Connection::Unknown,
            memory: None,
            only_looking: None,
            holding: Holding::default(),
            looked: None,
            copied: None,
            last_change: None,
            lists: Arc::default(),
            watched_list: None,
            hotkeys: hotkeys_of(root),
            keys_down: KeysDown::default(),
            stands_still: false,
        };
        std::thread::spawn(move || work.go_on(&asked));
        return Self { root: root.to_path_buf(), asks, shared };
    }

    pub(crate) fn game_root(&self) -> &Path
    {
        return &self.root;
    }

    pub(super) fn is_watched(&self)
    {
        *locked(&self.shared.watched) = Instant::now();
    }

    pub(super) fn shown(&self) -> ShownMemory
    {
        return locked(&self.shared.shown).clone();
    }

    pub(super) fn copied(&self) -> Option<Arc<Copied>>
    {
        return locked(&self.shared.shown).copied.clone();
    }

    pub(super) fn take_problem(&self) -> Option<AppError>
    {
        return locked(&self.shared.problem).take();
    }

    pub(super) fn ask(&self, ask: KeeperAsk)
    {
        // The thread ends only with this, so there is somebody to hear it.
        drop(self.asks.send(ask));
    }
}

/// What the thread has at hand.
struct Work
{
    root: PathBuf,
    context: egui::Context,
    shared: Arc<Shared>,
    connection: Connection,
    memory: Option<GameMemory>,
    only_looking: Option<String>,
    holding: Holding,
    looked: Option<(Vec<u64>, ValueKind)>,
    copied: Option<(u64, u64)>,
    /// The change that can be taken back next, as it was when something was last asked for or done with a key.
    last_change: Option<String>,
    lists: Arc<Vec<Things>>,
    /// The id of the list that is looked into.
    watched_list: Option<String>,
    /// Which entry each key switches.
    hotkeys: Vec<(Hotkey, String)>,
    keys_down: KeysDown,
    /// The game was let stand still. It goes on when the window is closed, as nobody else would let it.
    stands_still: bool,
}

impl Drop for Work
{
    fn drop(&mut self)
    {
        if let Some(memory) = self.memory.as_ref().filter(|_| return self.stands_still)
        {
            pause::resume(&memory.program);
        }
    }
}

fn hotkeys_of(root: &Path) -> Vec<(Hotkey, String)>
{
    let own = own_table(root).unwrap_or_default();
    return own.hotkeys().map(|(id, key)| return (key, id.to_string())).collect();
}

/// `names` are those of the entries, by their id.
fn shown_remembered(own: &OwnTable, names: &[(String, String)]) -> Vec<ShownRemembered>
{
    let name_of = |id: &String| return names.iter().find(|(own, _)| return own == id).map_or_else(|| return id.clone(), |(_, name)| return name.clone());
    return own.remembered.iter().map(|(id, one)| return ShownRemembered {
        id: id.clone(),
        name: one.name.clone(),
        values: one.values.iter().map(|value| return (name_of(&value.entry), value.value.clone())).collect(),
        key: own.keys.get(&key_id(id)).cloned(),
    }).collect();
}

impl Work
{
    fn go_on(&mut self, asked: &Receiver<KeeperAsk>)
    {
        let mut looked_last: Option<Instant> = None;
        let mut tried_last: Option<Instant> = None;
        let is_due = |last: Option<Instant>, every: Duration| return last.is_none_or(|last| return last.elapsed() >= every);
        loop
        {
            let is_listening = self.memory.is_some() && !self.hotkeys.is_empty();
            let wait = if self.holding.is_empty() && !is_listening { LOOK_EVERY } else { HOLD_EVERY };
            match asked.recv_timeout(wait)
            {
                Ok(ask) => {
                    if let Err(why) = self.answer(ask)
                    {
                        *locked(&self.shared.problem) = Some(why);
                    }
                    self.last_change = self.memory.as_ref().and_then(GameMemory::last_change);
                    looked_last = None;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let is_watched = locked(&self.shared.watched).elapsed() < UNWATCHED_AFTER;
            if !is_watched && self.holding.is_empty() && self.hotkeys.is_empty() && !self.stands_still
            {
                // Nobody looks, so the game is let go.
                self.memory = None;
                tried_last = None;
                continue;
            }
            if self.memory.as_ref().is_some_and(|memory| return !is_program_running_as(memory.run.process_id, Some(memory.run.started)))
            {
                self.memory = None;
                self.holding = Holding::default();
                self.looked = None;
                self.last_change = None;
                self.stands_still = false;
                tried_last = None;
            }
            if self.memory.is_none() && is_due(tried_last, TRY_EVERY)
            {
                tried_last = Some(Instant::now());
                self.connection = self.connect();
                looked_last = None;
            }
            if self.switch_by_keys()
            {
                self.last_change = self.memory.as_ref().and_then(GameMemory::last_change);
                looked_last = None;
            }
            self.keep_holding();
            if is_watched && is_due(looked_last, LOOK_EVERY)
            {
                looked_last = Some(Instant::now());
                self.look();
            }
        }
    }

    fn connect(&mut self) -> Connection
    {
        if game_programs(&self.root).is_empty()
        {
            return Connection::NotRunning;
        }
        self.only_looking = why_not(&self.root, Purpose::Change);
        let purpose = if self.only_looking.is_some() { Purpose::Look } else { Purpose::Change };
        return match GameMemory::open(&self.root, None, purpose)
        {
            Ok(memory) => {
                let version = memory.version.clone();
                self.stands_still = pause::is_paused(&memory.program);
                self.last_change = memory.last_change();
                self.lists = Arc::new(memory.lists.clone());
                self.memory = Some(memory);
                Connection::Open { version, only_looking: self.only_looking.clone() }
            }
            Err(why) => Connection::Refused(why.to_string()),
        };
    }

    /// Do what the keys are for that were pressed in the game. Returns whether there were any.
    fn switch_by_keys(&mut self) -> bool
    {
        let Some(process_id) = self.memory.as_ref().map(|memory| return memory.run.process_id) else
        {
            return false;
        };
        let is_in_game = keys::is_in_front(process_id);
        let pressed = self.keys_down.pressed(self.hotkeys.iter().map(|(key, _)| return *key), |key| return is_in_game && keys::is_down(key));
        for key in &pressed
        {
            let Some(id) = self.hotkeys.iter().find(|(own, _)| return own == key).map(|(_, id)| return id.clone()) else
            {
                continue;
            };
            match self.turn(id)
            {
                Ok(is_on) => keys::sound(is_on),
                Err(why) => *locked(&self.shared.problem) = Some(why),
            }
        }
        return !pressed.is_empty();
    }

    /// Switch a script, or hold a value or let it go. Returns whether it is on now.
    fn turn(&mut self, id: String) -> Result<bool, AppError>
    {
        match KeyAction::parse(&id)?
        {
            KeyAction::Turn(_) => {}
            KeyAction::Recall(remembered) =>
            {
                self.answer(KeeperAsk::PutBack(remembered))?;
                return Ok(true);
            }
            KeyAction::Change { entry, how, value } =>
            {
                let now = self.changing()?.change_value(&entry, how, &value)?;
                // What is held is held at the new value from now on.
                if let Some(hold) = self.holding.of(&entry)
                {
                    self.holding.hold(&entry, hold, &now);
                }
                return Ok(true);
            }
            KeyAction::ChangeList { list, within, column, value } =>
            {
                self.changing()?.change_list(&list, within, &column, &value)?;
                return Ok(true);
            }
            KeyAction::TakeBack =>
            {
                self.take_back()?;
                return Ok(false);
            }
        }
        let memory = self.changing()?;
        let is_script = memory.entry(&id)?.script.is_some();
        let is_on = if is_script { memory.switched_on.contains_key(&id) } else { self.holding.of(&id).is_some() };
        self.answer(match (is_script, is_on)
        {
            (true, _) => KeeperAsk::Switch { id, is_on: !is_on },
            (false, true) => KeeperAsk::Release(id),
            (false, false) => KeeperAsk::Hold { id, hold: Hold::Still },
        })?;
        return Ok(!is_on);
    }

    fn keep_holding(&mut self)
    {
        let Some(memory) = self.memory.as_ref().filter(|_| return !self.holding.is_empty()) else
        {
            return;
        };
        for (id, why) in self.holding.keep(&memory.table(), &memory.program, &memory.names())
        {
            self.holding.release(&id);
            *locked(&self.shared.problem) = Some(AppError::Usage(format!("`{id}` is not held any more: {why}")));
        }
    }

    /// Read everything the page shows.
    fn look(&self)
    {
        let nothing = Reading { at: None, text: None, choice: None };
        let key_of = |id: &str| return self.hotkeys.iter().find(|(_, own)| return own == id).map(|(key, _)| return key.to_string());
        let (rows, looked_at): (Vec<ShownEntry>, Vec<Option<String>>) = match &self.memory
        {
            Some(memory) => {
                let names = memory.names();
                let is_own = |id: &str| return memory.own.table.entries.iter().any(|own| return own.id == id);
                let rows = memory.table().entries.into_iter().map(|entry| {
                    let reading = if entry.script.is_some() { nothing.clone() } else { entry.read(&memory.program, &names) };
                    return ShownEntry {
                        is_on: memory.switched_on.contains_key(&entry.id),
                        hold: self.holding.of(&entry.id),
                        key: key_of(&entry.id),
                        is_own: is_own(&entry.id),
                        reading,
                        entry,
                    };
                });
                let looked = self.looked.iter().flat_map(|(places, kind)| return places.iter().map(|at| return value_at(memory, *at, *kind)));
                (rows.collect(), looked.collect())
            }
            None => {
                let own = own_table(&self.root).unwrap_or_default().table.entries;
                (own.into_iter().map(|entry| return ShownEntry { key: key_of(&entry.id), entry, reading: nothing.clone(), is_on: false, hold: None, is_own: true }).collect(), Vec::new())
            }
        };
        let names: Vec<(String, String)> = rows.iter().map(|row| return (row.entry.id.clone(), row.entry.name.clone())).collect();
        let own = self.memory.as_ref().map_or_else(|| return own_table(&self.root).unwrap_or_default(), |memory| return memory.own.clone());
        let remembered = shown_remembered(&own, &names);
        let speed = self.memory.as_ref().map(GameMemory::speed);
        let things = self.memory.as_ref().zip(self.watched_list.as_ref()).and_then(|(memory, id)| {
            let list = memory.lists.iter().find(|things| return things.id == *id)?;
            return Some(SeenThings { list: id.clone(), things: list.look(&memory.program) });
        });
        let copied = self.memory.as_ref().zip(self.copied).and_then(|(memory, (at, length))| return copy_from(&memory.program, at, length));
        // All at once: a game that runs without values would be told to have none.
        let mut shown = locked(&self.shared.shown);
        shown.connection = self.connection.clone();
        shown.speed = speed;
        shown.stands_still = self.stands_still;
        shown.rows = rows;
        shown.remembered = remembered;
        shown.looked_at = looked_at;
        shown.copied = copied.map(Arc::new);
        shown.last_change.clone_from(&self.last_change);
        shown.lists = Arc::clone(&self.lists);
        shown.keys = self.hotkeys.iter().map(|(key, line)| return (key.to_string(), line.clone())).collect();
        shown.things = things.map(Arc::new);
        drop(shown);
        self.context.request_repaint();
    }

    /// The opened memory, when it may be changed.
    fn changing(&mut self) -> Result<&mut GameMemory, AppError>
    {
        if let Some(why) = &self.only_looking
        {
            return Err(AppError::Usage(why.clone()));
        }
        return self.memory.as_mut().ok_or_else(|| return AppError::Usage("the game does not run".to_string()));
    }

    fn answer(&mut self, ask: KeeperAsk) -> Result<(), AppError>
    {
        match ask
        {
            KeeperAsk::Write { id, text } => {
                let hold = self.holding.of(&id);
                let memory = self.changing()?;
                let (entry, names) = (memory.entry(&id)?, memory.names());
                memory.change(&format!("{} = {text}", entry.name), |program| return entry.write(program, &names, &text).map_err(AppError::Usage))?;
                if let Some(hold) = hold
                {
                    self.holding.hold(&id, hold, &text);
                }
            }
            KeeperAsk::Hold { id, hold } => {
                let memory = self.changing()?;
                let now = memory.entry(&id)?.read(&memory.program, &memory.names()).text;
                let now = now.ok_or_else(|| return AppError::Usage(format!("`{id}` cannot be read now")))?;
                self.holding.hold(&id, hold, &now);
            }
            KeeperAsk::Release(id) => self.holding.release(&id),
            KeeperAsk::Remember { name, what } => {
                let memory = self.changing()?;
                let values = memory.values_now(&meant_entries(&memory.table(), &what)?)?;
                let mut own = own_table(&self.root)?;
                own.remember(&name, values)?;
                keep_own_table(&self.root, &own)?;
                return self.reload();
            }
            KeeperAsk::PutBack(id) => {
                let own = own_table(&self.root)?;
                let (_, remembered) = own.remembered_as(&id)?;
                self.changing()?.put_back(remembered)?;
                // What is held is held at the new value from now on.
                for one in &remembered.values
                {
                    if let Some(hold) = self.holding.of(&one.entry)
                    {
                        self.holding.hold(&one.entry, hold, &one.value);
                    }
                }
            }
            KeeperAsk::Forget(id) => {
                let mut own = own_table(&self.root)?;
                own.forget_remembered(&id)?;
                keep_own_table(&self.root, &own)?;
                return self.reload();
            }
            KeeperAsk::Key { id, key } => {
                let mut own = own_table(&self.root)?;
                own.set_key(&id, key.as_deref())?;
                keep_own_table(&self.root, &own)?;
                return self.reload();
            }
            KeeperAsk::Speed(factor) => return self.changing()?.set_speed(factor),
            KeeperAsk::Stand { is_still } => {
                let program = &self.changing()?.program;
                if is_still
                {
                    pause::pause(program).map_err(AppError::Usage)?;
                }
                else
                {
                    pause::resume(program);
                }
                self.stands_still = is_still;
                return Ok(());
            }
            KeeperAsk::Switch { id, is_on } => {
                let memory = self.changing()?;
                return if is_on { memory.switch_on(&id) } else { memory.switch_off(&id) };
            }
            KeeperAsk::Put(entry) => {
                let mut own = own_table(&self.root)?;
                own.put(entry)?;
                keep_own_table(&self.root, &own)?;
                return self.reload();
            }
            KeeperAsk::Remove(id) => {
                if self.memory.as_ref().is_some_and(|memory| return memory.switched_on.contains_key(&id))
                {
                    return Err(AppError::Usage(format!("switch `{id}` off before you remove it")));
                }
                self.holding.release(&id);
                let mut own = own_table(&self.root)?;
                own.remove(&id)?;
                keep_own_table(&self.root, &own)?;
                return self.reload();
            }
            KeeperAsk::Reload => return self.reload(),
            KeeperAsk::Look { places, kind } => self.looked = Some((places, kind)),
            KeeperAsk::Copy(stretch) => self.copied = stretch,
            KeeperAsk::WriteBytes { run, what, changes } => {
                let memory = self.changing()?;
                if memory.run != run
                {
                    return Err(AppError::Usage("the game was started anew since this list was found; look for it again".to_string()));
                }
                let write = |program: &dyn Space| return changes.iter().try_for_each(|(range, bytes)| return program.write(range.start, bytes));
                memory.change(&what, |program| return write(program).map_err(AppError::Usage))?;
            }
            KeeperAsk::TakeBack => return self.take_back(),
            KeeperAsk::Watch(list) => self.watched_list = list,
            KeeperAsk::GoBeside { list, slot } => {
                let memory = self.changing()?;
                if let Some(things) = memory.lists.iter().find(|things| return things.id == list)
                {
                    memory.go_beside(things, slot)?;
                }
            }
            KeeperAsk::WriteThings { list, column, places, text } => {
                let memory = self.changing()?;
                let things = memory.lists.iter().find(|things| return things.id == list);
                let column = things.and_then(|things| return things.column(&column));
                if let Some((things, column)) = things.zip(column)
                {
                    let whom = if places.len() == 1 { format!("one of {}", things.name) } else { format!("{} of {}", places.len(), things.name) };
                    // Whoever has gone since is left alone, also when the game was started anew.
                    memory.change(&format!("{} = {text} for {whom}", column.name), |program| return things.write(program, column, &places, &text).map_err(AppError::Usage))?;
                }
            }
        }
        return Ok(());
    }

    fn take_back(&mut self) -> Result<(), AppError>
    {
        let (what, taken) = self.changing()?.take_back(false)?;
        if let Some(memory) = &self.memory
        {
            // What is held is held at the value that it has again.
            let names = memory.names();
            for entry in &memory.table().entries
            {
                if let Some((hold, now)) = self.holding.of(&entry.id).zip(entry.read(&memory.program, &names).text)
                {
                    self.holding.hold(&entry.id, hold, &now);
                }
            }
            if taken.restored == 0
            {
                // Otherwise it would stand before all earlier ones for good.
                memory.forget_last_change()?;
            }
        }
        return match (taken.restored, taken.left)
        {
            (_, 0) => Ok(()),
            (0, _) => Err(AppError::Usage(format!("`{what}` was not taken back: the game has written there itself since"))),
            (_, left) => Err(AppError::Usage(format!("`{what}` was taken back but for {left} places, where the game has written itself since"))),
        };
    }

    fn reload(&mut self) -> Result<(), AppError>
    {
        self.hotkeys = hotkeys_of(&self.root);
        if let Some(memory) = &mut self.memory
        {
            memory.own = own_table(&self.root)?;
        }
        return Ok(());
    }
}
