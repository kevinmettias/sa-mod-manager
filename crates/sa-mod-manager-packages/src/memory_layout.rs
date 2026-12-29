//! `memory.toml`: what a running game keeps where, for each version of its program: the values a person
//! may want to see and change, the scripts that change its code, and what says that the memory of the
//! game is to be left alone.

#[cfg(test)]
mod tests;

use crate::package_store::{PackageOutcome, PackageRecord, PackageSet};
use crate::prelude::*;
use sa_mod_manager_live_memory::place::{MAIN, Names, Place};
use sa_mod_manager_live_memory::script;
use sa_mod_manager_live_memory::space::Space;
use sa_mod_manager_live_memory::table::{Choice, Entry, Table};
use sa_mod_manager_live_memory::things::{Count, IT, Near, Things, Used};

/// The file of a package that says this.
const MEMORY_FILE: &str = "memory.toml";
/// The one that has the names of vehicles and other values.
const NAMES_FILE: &str = "save-editor.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutSchema
{
    #[serde(default)]
    guard: Guard,
    #[serde(default)]
    version: Vec<VersionSchema>,
}

/// What says that a game watches over its memory. While one of these runs, the manager does not
/// open the memory of the game at all.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Guard
{
    /// Programs that run beside the game.
    pub programs: Vec<String>,
    /// Libraries inside of the game.
    pub modules: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionSchema
{
    name: String,
    /// The place the program was built for. The numbers of an `at` count from there.
    base: u64,
    known_by: ConditionSchema,
    #[serde(default)]
    value: Vec<ValueSchema>,
    #[serde(default)]
    script: Vec<ScriptSchema>,
    #[serde(default)]
    list: Vec<ListSchema>,
    #[serde(default)]
    crash: Vec<CrashSchema>,
}

/// A place where this version is known to crash.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CrashSchema
{
    /// The instructions that crash.
    at: Vec<u64>,
    /// What is wrong then, as a sentence for the person who plays.
    means: String,
    /// What to do about it, as a sentence.
    advice: String,
    /// What the function is called, for those who look into the program.
    function: Option<String>,
    /// Those who wrote the cause down only took it to be this one.
    #[serde(default)]
    is_assumed: bool,
    /// Where it was written down.
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConditionSchema
{
    at: PlaceSchema,
    is: u32,
}

/// `[0xB6F5F0, 0x540]`, a place of the program as it was built and then the pointers from there, or
/// the text form of a memory table.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PlaceSchema
{
    Steps(Vec<u64>),
    Text(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ValueSchema
{
    id: String,
    name: String,
    #[serde(default)]
    group: String,
    note: Option<String>,
    at: PlaceSchema,
    #[serde(rename = "type")]
    kind: String,
    length: Option<usize>,
    bits: Option<[u32; 2]>,
    min: Option<f64>,
    max: Option<f64>,
    #[serde(default)]
    hex: bool,
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptSchema
{
    id: String,
    name: String,
    #[serde(default)]
    group: String,
    note: Option<String>,
    text: String,
}

/// Things of one kind that the game has many of, such as its people.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListSchema
{
    id: String,
    name: String,
    note: Option<String>,
    /// Where the first begins.
    at: PlaceSchema,
    count: CountSchema,
    /// How many bytes each has.
    length: u64,
    used: Option<UsedSchema>,
    near: Option<NearSchema>,
    column: Vec<ColumnSchema>,
}

/// How far a thing is from the person who plays.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NearSchema
{
    /// The ids of the values with the place of the person.
    to: Vec<String>,
    /// The ids of the columns with the place of the thing.
    by: Vec<String>,
}

/// What is kept of each thing. Its `at` counts from the thing.
#[derive(Debug, Deserialize)]
struct ColumnSchema
{
    #[serde(flatten)]
    value: ValueSchema,
    /// The id of `[[names]]` in the `save-editor.toml` of the package, in place of `choices`.
    names: Option<String>,
    #[serde(default)]
    only_shown: bool,
}

/// `140`, or the place where the number stands.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CountSchema
{
    Always(u64),
    At(PlaceSchema),
}

/// A byte for each place of the list, which says whether something is in it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UsedSchema
{
    at: PlaceSchema,
    mask: u8,
    is: u8,
}

/// A place where a version of the program is known to crash, and what that means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashPlace
{
    /// The instructions, counted from the beginning of the program.
    pub at: Vec<u64>,
    pub means: String,
    pub advice: String,
    pub function: Option<String>,
    pub is_assumed: bool,
    pub source: String,
}

/// One version of a game's program.
#[derive(Clone, Debug)]
pub struct KnownProgram
{
    pub name: String,
    known_at: Place,
    known_is: u32,
    pub table: Table,
    /// Its people, its vehicles and whatever else it has many of.
    pub lists: Vec<Things>,
    pub crashes: Vec<CrashPlace>,
    /// The address of its mark as the program was built, when the mark stands at a fixed place.
    mark: Option<u64>,
}

/// What the packages of a game say about its memory.
#[derive(Clone, Debug, Default)]
pub struct MemoryLayout
{
    pub guard: Guard,
    pub versions: Vec<KnownProgram>,
}

impl PlaceSchema
{
    /// The text form, which counts from where the system put the program.
    fn text(&self, base: u64) -> Result<String, String>
    {
        let steps = match self
        {
            Self::Text(text) => return Place::parse(text).map(|_| return text.clone()),
            Self::Steps(steps) => steps,
        };
        let first = steps.first().ok_or("an address is empty")?;
        let offset = first.checked_sub(base).ok_or_else(|| return format!("the address {first:#x} lies before the `base`"))?;
        return Ok(way(format!("{MAIN}+0x{offset:X}"), steps));
    }

    /// The same for a place that is counted from a thing of a list.
    fn text_in_thing(&self) -> Result<String, String>
    {
        return match self
        {
            Self::Text(text) => Place::parse(text).map(|_| return text.clone()),
            Self::Steps(steps) => Ok(way(format!("{IT}+0x{:X}", steps.first().ok_or("a place is empty")?), steps)),
        };
    }
}

/// The pointers after the first step.
fn way(start: String, steps: &[u64]) -> String
{
    return steps.iter().skip(1).fold(start, |way, step| return format!("[{way}]+0x{step:X}"));
}

impl ValueSchema
{
    fn entry(self, at: String) -> Entry
    {
        return Entry {
            id: self.id,
            name: self.name,
            group: self.group,
            note: self.note,
            at: Some(at),
            kind: Some(self.kind),
            length: self.length,
            bits: self.bits,
            min: self.min,
            max: self.max,
            hex: self.hex,
            choices: self.choices,
            script: None,
        };
    }
}

impl ListSchema
{
    fn things(self, base: u64, names_of: NamesOf<'_>, values: &[Entry]) -> Result<Things, String>
    {
        let count = match self.count
        {
            CountSchema::Always(count) => Count::Always(count),
            CountSchema::At(at) => Count::At(at.text(base)?),
        };
        let used = self.used.map(|used| return Ok::<Used, String>(Used { at: used.at.text(base)?, mask: used.mask, is: used.is })).transpose()?;
        let near = self.near.map(|near| {
            let own = |id: &String| return values.iter().find(|value| return value.id == *id).cloned().ok_or_else(|| return format!("`near` names a value `{id}`, which is not in the table"));
            return Ok::<Near, String>(Near { to: near.to.iter().map(own).collect::<Result<_, _>>()?, by: near.by });
        }).transpose()?;
        let only_shown = self.column.iter().filter(|column| return column.only_shown).map(|column| return column.value.id.clone()).collect();
        let columns: Result<Vec<Entry>, String> = self.column.into_iter().map(|column| {
            let at = column.value.at.text_in_thing()?;
            let mut entry = column.value.entry(at);
            if let Some(names) = &column.names
            {
                entry.choices = names_of(names).ok_or_else(|| return format!("{NAMES_FILE} has no names `{names}`"))?;
            }
            return Ok(entry);
        }).collect();
        let things = Things { id: self.id, name: self.name, note: self.note, first: self.at.text(base)?, count, length: self.length, used, columns: columns?, only_shown, near };
        things.check()?;
        return Ok(things);
    }
}

impl CrashSchema
{
    fn place(self, base: u64) -> Result<CrashPlace, String>
    {
        let at: Result<Vec<u64>, String> = self.at.iter().map(|at| return at.checked_sub(base).ok_or_else(|| return format!("crash: the address {at:#x} lies before the `base`"))).collect();
        let at = at?;
        if at.is_empty() || self.means.trim().is_empty() || self.advice.trim().is_empty()
        {
            return Err("a crash needs `at`, `means` and `advice`".to_string());
        }
        return Ok(CrashPlace { at, means: self.means, advice: self.advice, function: self.function, is_assumed: self.is_assumed, source: self.source });
    }
}

impl KnownProgram
{
    /// What is known about a crash so many bytes from the beginning of the program.
    #[must_use]
    pub fn crash_at(&self, offset: u64) -> Option<&CrashPlace>
    {
        return self.crashes.iter().find(|crash| return crash.at.contains(&offset));
    }

    /// The address that tells this version from others, and the number of four bytes that stands there, to look for it
    /// in the file of the program. Nothing when only the running program has it.
    #[must_use]
    pub fn mark(&self) -> Option<(u64, u32)>
    {
        return self.mark.map(|at| return (at, self.known_is));
    }

    fn parse(schema: VersionSchema, names_of: NamesOf<'_>) -> Result<Self, String>
    {
        let base = schema.base;
        let mut entries = Vec::new();
        for value in schema.value
        {
            let at = value.at.text(base).map_err(|why| return format!("`{}`: {why}", value.id))?;
            entries.push(value.entry(at));
        }
        for written in schema.script
        {
            script::check(&written.text).map_err(|why| return format!("`{}`: {why}", written.id))?;
            entries.push(Entry {
                id: written.id,
                name: written.name,
                group: written.group,
                note: written.note,
                script: Some(written.text),
                ..Entry::default()
            });
        }
        let mut ids = BTreeSet::new();
        for entry in &entries
        {
            entry.check()?;
            if !ids.insert(entry.id.as_str())
            {
                return Err(format!("`{}` is there twice", entry.id));
            }
        }
        let lists: Result<Vec<Things>, String> = schema.list.into_iter().map(|list| {
            let id = list.id.clone();
            return list.things(base, names_of, &entries).map_err(|why| return format!("list `{id}`: {why}"));
        }).collect();
        let known_at = schema.known_by.at.text(base).and_then(|text| return Place::parse(&text))?;
        let mark = match &schema.known_by.at
        {
            PlaceSchema::Steps(steps) if steps.len() == 1 => steps.first().copied(),
            _ => None,
        };
        let crashes = schema.crash.into_iter().map(|crash| return crash.place(base)).collect::<Result<Vec<_>, _>>()?;
        let mut places = BTreeSet::new();
        if let Some(twice) = crashes.iter().flat_map(|crash| return &crash.at).find(|at| return !places.insert(**at))
        {
            return Err(format!("the crash at {:#x} is there twice", twice.saturating_add(base)));
        }
        return Ok(Self { name: schema.name, known_at, known_is: schema.known_by.is, table: Table { entries }, lists: lists?, crashes, mark });
    }

    /// Whether the program that runs there is this version.
    #[must_use]
    pub fn is_it(&self, space: &dyn Space) -> bool
    {
        let mut found = [0; 4];
        let at = self.known_at.find(space, &Names::new());
        return at.is_some_and(|at| return space.read(at, &mut found)) && u32::from_le_bytes(found) == self.known_is;
    }
}

impl MemoryLayout
{
    /// The version that runs there, when the packages know it.
    #[must_use]
    pub fn version_of(&self, space: &dyn Space) -> Option<&KnownProgram>
    {
        return self.versions.iter().find(|version| return version.is_it(space));
    }
}

/// The names that a package has for the values of a kind, by their id.
type NamesOf<'n> = &'n dyn Fn(&str) -> Option<Vec<Choice>>;

/// Read a `memory.toml` that stands by itself.
///
/// # Errors
/// When a field, a place, a type or a script in it is wrong.
pub fn parse_memory_layout(text: &str) -> Result<MemoryLayout, AppError>
{
    return parse_with_names(text, &|_| return None);
}

/// The lists of names of a `save-editor.toml`. What else is in it is checked where saves are edited.
fn named_values(text: &str) -> BTreeMap<String, Vec<Choice>>
{
    #[derive(Deserialize)]
    struct Named
    {
        id: String,
        values: Vec<(i64, String)>,
    }
    #[derive(Default, Deserialize)]
    struct Names
    {
        #[serde(default)]
        names: Vec<Named>,
    }
    let lists: Names = toml::from_str(text).unwrap_or_default();
    return lists.names.into_iter().map(|named| {
        let choices = named.values.into_iter().map(|(value, name)| return Choice { value: value.to_string(), name });
        return (named.id, choices.collect());
    }).collect();
}

fn parse_with_names(text: &str, names_of: NamesOf<'_>) -> Result<MemoryLayout, AppError>
{
    let refused = |why: String| return AppError::Usage(format!("{MEMORY_FILE}: {why}"));
    let schema: LayoutSchema = toml::from_str(text).map_err(|err| return refused(err.to_string()))?;
    let mut versions = Vec::new();
    for version in schema.version
    {
        let name = version.name.clone();
        versions.push(KnownProgram::parse(version, names_of).map_err(|why| return refused(format!("version `{name}`: {why}")))?);
    }
    return Ok(MemoryLayout { guard: schema.guard, versions });
}

/// What the package `package_id` and the ones it builds on say about the memory of their game.
///
/// # Errors
/// When a `memory.toml` of them cannot be read.
pub fn memory_layout_of(packages: &PackageSet, package_id: &str) -> Result<MemoryLayout, AppError>
{
    let mut layout = MemoryLayout::default();
    let mut waiting = vec![package_id.to_string()];
    let mut seen = BTreeSet::new();
    while let Some(id) = waiting.pop()
    {
        let record = packages.records().iter().find(|record| return record.id == id);
        let Some(record) = record.filter(|record| return matches!(record.outcome, PackageOutcome::Loaded(_))) else
        {
            continue;
        };
        if !seen.insert(id)
        {
            continue;
        }
        waiting.extend(record.dependency_ids());
        let Some(own) = read_layout(record)? else
        {
            continue;
        };
        layout.guard.programs.extend(own.guard.programs);
        layout.guard.modules.extend(own.guard.modules);
        layout.versions.extend(own.versions);
    }
    return Ok(layout);
}

fn read_layout(record: &PackageRecord) -> Result<Option<MemoryLayout>, AppError>
{
    let path = record.directory.join(MEMORY_FILE);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())))?;
    return parse_in_package(&text, &record.directory).map(Some).map_err(|err| return record.file_problem(&err));
}

/// Read the text of a `memory.toml` with the lists of names that the package in this folder
/// has for its save editor.
pub(crate) fn parse_in_package(text: &str, directory: &Path) -> Result<MemoryLayout, AppError>
{
    let names = std::cell::OnceCell::new();
    let names_of = |id: &str| {
        let named: &BTreeMap<String, Vec<Choice>> = names.get_or_init(|| return named_values(&fs::read_to_string(directory.join(NAMES_FILE)).unwrap_or_default()));
        return named.get(id).cloned();
    };
    return parse_with_names(text, &names_of);
}
