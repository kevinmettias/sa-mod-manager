//! What is kept about the memory of a game in its state folder: the person's own table, and for the
//! program that runs now the last search and the scripts that are on.

use crate::prelude::{AppError, BTreeMap, Deserialize, Path, PathBuf, Serialize, fs, log_warn, state_directory, write_bytes_atomic};
use sa_mod_manager_live_memory::hotkey::Hotkey;
use sa_mod_manager_live_memory::place::{Names, Place};
use sa_mod_manager_live_memory::recording::Step;
use sa_mod_manager_live_memory::scan::Scan;
use sa_mod_manager_live_memory::script::Applied;
use sa_mod_manager_live_memory::table::{Entry, Table};
use super::Run;
use super::key_actions::KeyAction;
use super::remembered::Remembered;

const TABLE_FILE: &str = "table.json";
const STRUCTURE_FILE: &str = "structure.bin";
const SCAN_FILE: &str = "search.bin";
const SCRIPTS_FILE: &str = "switched-on.json";
/// Apart from the scripts, whose ids the person chooses.
const CLOCKS_FILE: &str = "clocks.json";
const WAYS_FILE: &str = "pointers.json";
const STEPS_FILE: &str = "steps.json";

/// What the person added for a game: entries, and names for places.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnTable
{
    pub table: Table,
    pub names: Names,
    /// The key that switches an entry while the game is played, by the id of the entry. That can also be
    /// one that a package knows.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub keys: BTreeMap<String, String>,
    /// Values that were remembered together, by their id.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub remembered: BTreeMap<String, Remembered>,
}

#[derive(Serialize, Deserialize)]
struct SwitchedOn
{
    process_id: u32,
    started: u64,
    scripts: BTreeMap<String, Applied>,
}

fn path_of(game_root: &Path, file: &str) -> PathBuf
{
    return state_directory(game_root).join("memory").join(file);
}

fn write<Value: Serialize>(game_root: &Path, file: &str, value: &Value) -> Result<(), AppError>
{
    let text = serde_json::to_vec_pretty(value).map_err(|err| return AppError::Tool(format!("write {file}: {err}")))?;
    return write_bytes_atomic(&path_of(game_root, file), &text);
}

/// The person's table of this game; an empty one when there is none.
pub fn own_table(game_root: &Path) -> Result<OwnTable, AppError>
{
    let path = path_of(game_root, TABLE_FILE);
    if !path.is_file()
    {
        return Ok(OwnTable::default());
    }
    let text = fs::read_to_string(&path).map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())))?;
    return serde_json::from_str(&text).map_err(|err| return AppError::Usage(format!("{}: {err}", path.display())));
}

pub fn keep_own_table(game_root: &Path, own: &OwnTable) -> Result<(), AppError>
{
    return write(game_root, TABLE_FILE, own);
}

impl OwnTable
{
    /// Add an entry, or replace the one with its id. Without an id it gets one from its name.
    pub fn put(&mut self, mut entry: Entry) -> Result<String, AppError>
    {
        if entry.id.is_empty()
        {
            entry.id = self.free_id(&entry.name);
        }
        entry.check().map_err(AppError::Usage)?;
        let id = entry.id.clone();
        match self.table.entries.iter_mut().find(|known| return known.id == id)
        {
            Some(known) => *known = entry,
            None => self.table.entries.push(entry),
        }
        return Ok(id);
    }

    fn free_id(&self, name: &str) -> String
    {
        let words = name.to_lowercase();
        let words: Vec<&str> = words.split(|letter: char| return !letter.is_ascii_alphanumeric()).filter(|word| return !word.is_empty()).collect();
        let stem = if words.is_empty() { "entry".to_string() } else { words.join("-") };
        let numbered = |number: u32| return if number < 2 { stem.clone() } else { format!("{stem}-{number}") };
        let is_free = |id: &String| return !self.table.entries.iter().any(|entry| return entry.id == *id);
        return (1u32..).map(numbered).find(is_free).unwrap_or(stem);
    }

    /// Take over the entries and names of another table. Entries that have the id of one that is there
    /// already get another. Returns how many there were.
    pub fn take_in(&mut self, table: Table, names: Names) -> Result<usize, AppError>
    {
        let count = table.entries.len();
        for mut entry in table.entries
        {
            if self.table.entries.iter().any(|known| return known.id == entry.id)
            {
                entry.id = self.free_id(&entry.name);
            }
            self.put(entry)?;
        }
        self.names.extend(names);
        return Ok(count);
    }

    /// Give an entry a key, or take it away.
    pub fn set_key(&mut self, id: &str, key: Option<&str>) -> Result<(), AppError>
    {
        let Some(key) = key else
        {
            self.keys.remove(id);
            self.keys.remove(&KeyAction::parse(id)?.line());
            return Ok(());
        };
        let key = Hotkey::parse(key).map_err(AppError::Usage)?.to_string();
        // Two spellings of one thing would have two keys.
        let id = KeyAction::parse(id)?.line();
        let id = id.as_str();
        if let Some((other, _)) = self.keys.iter().find(|(other, taken)| return **taken == key && *other != id)
        {
            return Err(AppError::Usage(format!("{key} is the key of `{other}` already")));
        }
        self.keys.insert(id.to_string(), key);
        return Ok(());
    }

    /// The entries that have a key.
    pub fn hotkeys(&self) -> impl Iterator<Item = (&str, Hotkey)>
    {
        return self.keys.iter().filter_map(|(id, key)| return Some((id.as_str(), Hotkey::parse(key).ok()?)));
    }

    pub fn remove(&mut self, id: &str) -> Result<Entry, AppError>
    {
        let index = self.table.entries.iter().position(|entry| return entry.id == id);
        let index = index.ok_or_else(|| return AppError::Usage(format!("your table has no entry `{id}`")))?;
        // With it go the keys that change it.
        self.keys.retain(|line, _| return !matches!(KeyAction::parse(line), Ok(KeyAction::Turn(entry) | KeyAction::Change { entry, .. }) if entry == id));
        return Ok(self.table.entries.remove(index));
    }
}

/// The scripts that are on in this run of the program. Those of one that ended went with it.
pub(super) fn switched_on(game_root: &Path, run: Run) -> BTreeMap<String, Applied>
{
    return kept_scripts(game_root, run, SCRIPTS_FILE);
}

fn kept_scripts(game_root: &Path, run: Run, file: &str) -> BTreeMap<String, Applied>
{
    let kept = fs::read(path_of(game_root, file)).ok();
    let kept: Option<SwitchedOn> = kept.and_then(|text| return serde_json::from_slice(&text).ok());
    let kept = kept.filter(|kept| return kept.process_id == run.process_id && kept.started == run.started);
    return kept.map(|kept| return kept.scripts).unwrap_or_default();
}

pub(super) fn keep_switched_on(game_root: &Path, run: Run, scripts: &BTreeMap<String, Applied>) -> Result<(), AppError>
{
    let kept = SwitchedOn { process_id: run.process_id, started: run.started, scripts: scripts.clone() };
    return write(game_root, SCRIPTS_FILE, &kept);
}

/// What was put into this run of the program to change its speed.
pub(super) fn taken_clocks(game_root: &Path, run: Run) -> Option<Applied>
{
    return kept_scripts(game_root, run, CLOCKS_FILE).into_values().next();
}

pub(super) fn keep_taken_clocks(game_root: &Path, run: Run, taken: &Applied) -> Result<(), AppError>
{
    let scripts = BTreeMap::from([("clocks".to_string(), taken.clone())]);
    return write(game_root, CLOCKS_FILE, &SwitchedOn { process_id: run.process_id, started: run.started, scripts });
}

/// The changes that were made to one run of the program.
#[derive(Default, Serialize, Deserialize)]
struct KeptSteps
{
    process_id: u32,
    started: u64,
    steps: Vec<Step>,
}

/// The changes that were made to this run of the program, the last one at the end.
pub(super) fn kept_steps(game_root: &Path, run: Run) -> Vec<Step>
{
    let kept: Option<KeptSteps> = fs::read(path_of(game_root, STEPS_FILE)).ok().and_then(|text| return serde_json::from_slice(&text).ok());
    return kept.filter(|kept| return kept.process_id == run.process_id && kept.started == run.started).map(|kept| return kept.steps).unwrap_or_default();
}

pub(super) fn keep_steps(game_root: &Path, run: Run, steps: Vec<Step>) -> Result<(), AppError>
{
    return write(game_root, STEPS_FILE, &KeptSteps { process_id: run.process_id, started: run.started, steps });
}

/// So many steps of a search can be taken back.
const EARLIER_SCANS: usize = 5;
/// A step that takes more room than this on the disk is not kept.
const LARGEST_EARLIER: u64 = 1 << 30;

/// The search as it was `steps` before now.
fn earlier_scan(game_root: &Path, steps: usize) -> PathBuf
{
    return if steps == 0 { path_of(game_root, SCAN_FILE) } else { path_of(game_root, &format!("earlier-{steps}-{SCAN_FILE}")) };
}

/// Keep a search after another step of it. The one before it can be taken back with [`step_back`].
pub fn keep_next_scan(game_root: &Path, run: Run, scan: &Scan) -> Result<(), AppError>
{
    let is_small = fs::metadata(earlier_scan(game_root, 0)).is_ok_and(|about| return about.len() <= LARGEST_EARLIER);
    if is_small
    {
        for steps in (0..EARLIER_SCANS).rev()
        {
            let (from, to) = (earlier_scan(game_root, steps), earlier_scan(game_root, steps.saturating_add(1)));
            if from.is_file()
            {
                fs::rename(&from, &to).map_err(|err| return AppError::Usage(format!("cannot keep the last step of the search in {}: {err}", to.display())))?;
            }
        }
    }
    else
    {
        forget_earlier(game_root);
    }
    return keep(game_root, run, scan);
}

/// Take the last step of the search back. Returns the search as it was before.
pub fn step_back(game_root: &Path, run: Run) -> Result<Scan, AppError>
{
    kept_scan(game_root, run)?;
    if !earlier_scan(game_root, 1).is_file()
    {
        return Err(AppError::Usage("no step of this search can be taken back".to_string()));
    }
    for steps in 0..EARLIER_SCANS
    {
        let (from, to) = (earlier_scan(game_root, steps.saturating_add(1)), earlier_scan(game_root, steps));
        if from.is_file()
        {
            fs::rename(&from, &to).map_err(|err| return AppError::Usage(format!("cannot take the step back to {}: {err}", to.display())))?;
        }
    }
    return kept_scan(game_root, run);
}

fn forget_earlier(game_root: &Path)
{
    for path in (1..=EARLIER_SCANS).map(|steps| return earlier_scan(game_root, steps)).filter(|path| return path.is_file())
    {
        if let Err(error) = fs::remove_file(&path)
        {
            log_warn!("a step of the last search stays in {}: {error}", path.display());
        }
    }
}

/// Keep a search that was just begun, for the next command to go on with.
pub fn keep_scan(game_root: &Path, run: Run, scan: &Scan) -> Result<(), AppError>
{
    forget_earlier(game_root);
    return keep(game_root, run, scan);
}

fn keep(game_root: &Path, run: Run, scan: &Scan) -> Result<(), AppError>
{
    let mut bytes = run.process_id.to_le_bytes().to_vec();
    bytes.extend(run.started.to_le_bytes());
    bytes.extend(scan.to_bytes());
    return write_bytes_atomic(&path_of(game_root, SCAN_FILE), &bytes);
}

/// The search that was begun in this run of the program.
pub fn kept_scan(game_root: &Path, run: Run) -> Result<Scan, AppError>
{
    let begin = || return AppError::Usage("no search was begun in this run of the game; begin one with `memory scan`".to_string());
    let bytes = fs::read(path_of(game_root, SCAN_FILE)).map_err(|_| return begin())?;
    let (process_id, rest) = bytes.split_first_chunk().ok_or_else(begin)?;
    let (started, scan) = rest.split_first_chunk().ok_or_else(begin)?;
    if u32::from_le_bytes(*process_id) != run.process_id || u64::from_le_bytes(*started) != run.started
    {
        return Err(begin());
    }
    return Scan::from_bytes(scan).map_err(|why| return AppError::Usage(format!("the search cannot be read: {why}")));
}

pub fn forget_scan(game_root: &Path)
{
    forget_earlier(game_root);
    let path = path_of(game_root, SCAN_FILE);
    if path.is_file()
        && let Err(error) = fs::remove_file(&path)
    {
        log_warn!("the last search stays in {}: {error}", path.display());
    }
}

/// Keep a structure as it is now, to see later what changed in it.
pub fn keep_structure(game_root: &Path, run: Run, at: u64, bytes: &[u8]) -> Result<(), AppError>
{
    let head = [run.process_id.to_le_bytes().to_vec(), run.started.to_le_bytes().to_vec(), at.to_le_bytes().to_vec()].concat();
    return write_bytes_atomic(&path_of(game_root, STRUCTURE_FILE), &[&head, bytes].concat());
}

/// The structure that was kept in this run of the game: where it is, and what was in it.
pub fn kept_structure(game_root: &Path, run: Run) -> Result<(u64, Vec<u8>), AppError>
{
    let none = || return AppError::Usage("no structure was kept in this run of the game; `memory structure <place> --keep` keeps one".to_string());
    let bytes = fs::read(path_of(game_root, STRUCTURE_FILE)).map_err(|_| return none())?;
    let (process_id, rest) = bytes.split_first_chunk().ok_or_else(none)?;
    let (started, rest) = rest.split_first_chunk().ok_or_else(none)?;
    let (at, own) = rest.split_first_chunk().ok_or_else(none)?;
    if u32::from_le_bytes(*process_id) != run.process_id || u64::from_le_bytes(*started) != run.started
    {
        return Err(none());
    }
    return Ok((u64::from_le_bytes(*at), own.to_vec()));
}

/// Keep the ways to a place that a pointer search found. They are tried again after the game was
/// started anew, which is what tells a real way from a chance one.
pub fn keep_ways(game_root: &Path, ways: &[Place]) -> Result<(), AppError>
{
    let ways: Vec<String> = ways.iter().map(ToString::to_string).collect();
    return write(game_root, WAYS_FILE, &ways);
}

pub fn kept_ways(game_root: &Path) -> Result<Vec<Place>, AppError>
{
    let none = || return AppError::Usage("no ways are kept; look for some with `memory pointers <place>`".to_string());
    let text = fs::read(path_of(game_root, WAYS_FILE)).map_err(|_| return none())?;
    let ways: Vec<String> = serde_json::from_slice(&text).map_err(|_| return none())?;
    return ways.iter().map(|way| return Place::parse(way).map_err(AppError::Usage)).collect();
}
