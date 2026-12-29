//! The memory of the running game: whether the manager may open it, what its packages and the person
//! have in its table, and what is kept from one command to the next.

pub use crate::capabilities::memory_layout::CrashPlace;
use crate::capabilities::memory_layout::{Guard, MemoryLayout, memory_layout_of};
use crate::capabilities::package_store::{PackageOutcome, PackageRecord, platform_packages};
use crate::game::GameContext;
use crate::game_launch::{is_in_folder, program_start_ticks, running_install_programs, running_program_names};
use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::workspace::code_names::{CodeNames, CodeUse};
use sa_mod_manager_live_memory::place::{Names, Place};
use sa_mod_manager_live_memory::script::starting::{Wish, starting_script};
use sa_mod_manager_live_memory::script::{Applied, switch_off, switch_on};
use sa_mod_manager_live_memory::space::{Module, Space};
use sa_mod_manager_live_memory::speed;
use sa_mod_manager_live_memory::system::trace::{Trace, TraceOptions, trace};
use sa_mod_manager_live_memory::system::{Access, RunningProgram};
use sa_mod_manager_live_memory::table::{Entry, Table};
use sa_mod_manager_live_memory::things::Things;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub mod changed_code;
pub(crate) mod crash_places;
pub mod kept;
pub mod key_actions;
pub mod loaded_mods;
pub mod named_code;
mod permission;
pub mod remembered;
pub mod steps;
#[cfg(test)]
mod tests;

pub use self::kept::OwnTable;

/// What the memory of the game is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose
{
    Look,
    Change,
}

/// One start of a program. A number of a program is given out again after it ended, the two together are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run
{
    pub process_id: u32,
    pub started: u64,
}

/// A program of the game that runs.
#[derive(Clone, Debug)]
pub struct GameProgram
{
    pub run: Run,
    pub name: String,
}

/// The opened memory of a running game.
pub struct GameMemory
{
    pub program: RunningProgram,
    pub run: Run,
    /// The version of the program, when a package knows it.
    pub version: Option<String>,
    /// What the packages know about this version.
    pub known: Table,
    /// The things that this version has many of, such as its people.
    pub lists: Vec<Things>,
    /// What the person added.
    pub own: OwnTable,
    /// The scripts that are switched on, by the id of their entry.
    pub switched_on: std::collections::BTreeMap<String, Applied>,
    game_root: PathBuf,
}

/// The programs of the game in this folder that run now.
pub fn game_programs(game_root: &Path) -> Vec<GameProgram>
{
    let names = running_program_names();
    let running = running_install_programs(game_root).into_iter().filter_map(|process_id| {
        let run = Run { process_id, started: program_start_ticks(process_id)? };
        let name = names.iter().find(|(_, id)| return *id == process_id).map(|(name, _)| return name.clone());
        return Some(GameProgram { run, name: name.unwrap_or_default() });
    });
    return running.collect();
}

/// What the program of the game in this folder is called, whether it runs or not. The places of a table
/// begin with it.
pub fn program_name(game_root: &Path) -> String
{
    let running = game_programs(game_root).into_iter().next().map(|program| return program.name);
    return running.unwrap_or_else(|| {
        let install = GameContext::resolve(game_root).install;
        return install.and_then(|install| return Some(Path::new(&install.executable).file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    });
}

fn layout_of(game_root: &Path) -> Result<MemoryLayout, AppError>
{
    let context = GameContext::resolve(game_root);
    context.ensure_unambiguous()?;
    let packages = platform_packages().unwrap_or_default();
    let Some(game) = context.game_package().map(|package| return &package.game) else
    {
        return Ok(MemoryLayout::default());
    };
    let is_of_game = |record: &&PackageRecord| return matches!(&record.outcome, PackageOutcome::Loaded(package) if package.game == *game);
    return packages.records().iter().find(is_of_game).map_or_else(|| return Ok(MemoryLayout::default()), |record| {
        return memory_layout_of(&packages, record.id.as_str());
    });
}

/// Why the memory of this game may not be opened for `purpose`, before anything of it is touched.
pub fn why_not(game_root: &Path, purpose: Purpose) -> Option<String>
{
    // What watches over the game is not known without the package, and then nothing is opened.
    return match layout_of(game_root)
    {
        Ok(layout) => permission::why_not(game_root, purpose, &layout.guard),
        Err(why) => Some(why.to_string()),
    };
}

impl GameMemory
{
    /// Open the memory of the game in this folder while it runs. `process_id` says which of its programs
    /// when there are several.
    pub fn open(game_root: &Path, process_id: Option<u32>, purpose: Purpose) -> Result<Self, AppError>
    {
        let layout = layout_of(game_root)?;
        if let Some(why) = permission::why_not(game_root, purpose, &layout.guard)
        {
            return Err(AppError::Usage(why));
        }
        let (program, run, version) = open_program(game_root, process_id, purpose, &layout)?;
        if let Some(why) = watched_from_inside(&program, &layout.guard)
        {
            return Err(AppError::Usage(why));
        }
        let known = version.as_ref().and_then(|name| return layout.versions.into_iter().find(|version| return version.name == *name));
        let (known, lists) = known.map(|version| return (version.table, version.lists)).unwrap_or_default();
        return Ok(Self {
            program,
            run,
            version,
            known,
            lists,
            own: kept::own_table(game_root)?,
            switched_on: kept::switched_on(game_root, run),
            game_root: game_root.to_path_buf(),
        });
    }

    pub fn game_root(&self) -> &Path
    {
        return &self.game_root;
    }

    /// Every entry: the person's own, and what the packages know that they did not replace.
    pub fn table(&self) -> Table
    {
        let own = &self.own.table.entries;
        let known = self.known.entries.iter().filter(|entry| return !own.iter().any(|own| return own.id == entry.id));
        return Table { entries: known.chain(own).cloned().collect() };
    }

    /// The names that places can be counted from: the person's, and those of the scripts that are on.
    pub fn names(&self) -> Names
    {
        let mut names = self.own.names.clone();
        names.extend(self.switched_on.values().flat_map(|applied| return applied.shared.clone()));
        return names;
    }

    pub fn entry(&self, id: &str) -> Result<Entry, AppError>
    {
        let own = self.own.table.entries.iter();
        let found = own.chain(&self.known.entries).find(|entry| return entry.id == id).cloned();
        return found.ok_or_else(|| return AppError::Usage(format!("the table has no entry `{id}`; see `memory table`")));
    }

    /// Where the text says: the id of an entry, a name, or a place as memory tools write it.
    pub fn place(&self, text: &str) -> Result<u64, AppError>
    {
        let written = self.entry(text).ok().and_then(|entry| return entry.at).unwrap_or_else(|| return text.to_string());
        let place = Place::parse(&written).map_err(AppError::Usage)?;
        return place.find(&self.program, &self.names()).ok_or_else(|| {
            return AppError::Usage(format!("`{written}` leads nowhere now: a module, a name or a pointer on the way is not there"));
        });
    }

    /// Switch the script of an entry on. It is remembered until the game ends.
    pub fn switch_on(&mut self, id: &str) -> Result<(), AppError>
    {
        let entry = self.entry(id)?;
        let script = entry.script.ok_or_else(|| return AppError::Usage(format!("`{id}` is a value and not a script")))?;
        if self.switched_on.contains_key(id)
        {
            return Err(AppError::Usage(format!("`{id}` is on already")));
        }
        let applied = switch_on(&self.program, &script, &self.names()).map_err(|why| return AppError::Usage(format!("`{id}`: {why}")))?;
        self.switched_on.insert(id.to_string(), applied);
        return kept::keep_switched_on(&self.game_root, self.run, &self.switched_on);
    }

    /// Switch the script of an entry off again.
    pub fn switch_off(&mut self, id: &str) -> Result<(), AppError>
    {
        let entry = self.entry(id)?;
        let applied = self.switched_on.get(id).ok_or_else(|| return AppError::Usage(format!("`{id}` is not on")))?;
        let script = entry.script.unwrap_or_default();
        switch_off(&self.program, &script, &self.names(), applied).map_err(|why| return AppError::Usage(format!("`{id}`: {why}")))?;
        self.switched_on.remove(id);
        return kept::keep_switched_on(&self.game_root, self.run, &self.switched_on);
    }
}

impl GameMemory
{
    /// As many of the bytes at an address as there are up to the length.
    pub fn bytes_there(&self, at: u64, length: usize) -> Vec<u8>
    {
        return self.program.bytes(at, length).unwrap_or_else(|| {
            // What is behind may belong to nobody, so it is read up to the end of its page.
            let page = usize::try_from(0x1000_u64.saturating_sub(at & 0xFFF)).unwrap_or(1);
            return self.program.bytes(at, page.min(length)).unwrap_or_default();
        });
    }

    /// Which code of the game and of its mods uses a place.
    pub fn uses_of(&self, place: u64) -> Vec<CodeUse>
    {
        let is_own = |module: &&Module| return is_in_folder(Path::new(&module.path), &self.game_root);
        let own = self.program.modules().iter().filter(is_own);
        let names = own.filter_map(|module| return CodeNames::of(&fs::read(&module.path).ok()?, Some(module.base)));
        let read = |at: u64, length: usize| return self.bytes_there(at, length);
        return names.flat_map(|names| return names.uses(&[place], &read)).collect();
    }

    /// A script to begin with, for the instruction at a place: it takes it out, or puts own code in its place.
    pub fn starting_script(&self, place: u64, wish: Wish) -> Result<String, AppError>
    {
        return starting_script(&self.program, place, wish).map_err(AppError::Usage);
    }

    /// What the game does from a place in its code on. Only its own files are followed, those of its mods
    /// included, and what they call of the system is run and not shown.
    pub fn trace(&self, place: u64, most_steps: usize, goes_into_calls: bool, most_time: Duration, is_stopped: &AtomicBool) -> Result<Trace, AppError>
    {
        let is_own = |module: &&Module| return is_in_folder(Path::new(&module.path), &self.game_root);
        let own: Vec<&Module> = self.program.modules().iter().filter(is_own).collect();
        // Code that a mod or a script made while the game ran is in no file, and no other program's either.
        let is_of_game = |at: u64| return own.iter().any(|module| return module.holds(at)) || !self.program.modules().iter().any(|module| return module.holds(at));
        let options = TraceOptions { place, most_steps, goes_into_calls, most_time, is_of_game: &is_of_game };
        return trace(&self.program, &options, is_stopped).map_err(AppError::Usage);
    }

    /// How fast time goes for the game, where 1 is as usual.
    #[must_use]
    pub fn speed(&self) -> f64
    {
        let taken = kept::taken_clocks(&self.game_root, self.run);
        return taken.and_then(|taken| return speed::factor(&self.program, &taken)).unwrap_or(1.0);
    }

    /// Let time go `factor` times as fast for the game. Its own files ask for the time, so only those are
    /// changed, and the parts of the system that it uses go on as they were.
    pub fn set_speed(&mut self, factor: f64) -> Result<(), AppError>
    {
        speed::check_factor(factor).map_err(AppError::Usage)?;
        let taken = match kept::taken_clocks(&self.game_root, self.run)
        {
            Some(taken) => taken,
            None =>
            {
                let is_own = |module: &&Module| return is_in_folder(Path::new(&module.path), &self.game_root);
                let own: Vec<Module> = self.program.modules().iter().filter(is_own).cloned().collect();
                let taken = speed::take_clocks(&self.program, &own).map_err(AppError::Usage)?;
                kept::keep_taken_clocks(&self.game_root, self.run, &taken)?;
                taken
            }
        };
        return speed::set_factor(&self.program, &taken, factor).map_err(AppError::Usage);
    }
}

/// Open the program that is asked for; without a wish the one whose version a package knows, or the only one.
fn open_program(
    game_root: &Path,
    process_id: Option<u32>,
    purpose: Purpose,
    layout: &MemoryLayout,
) -> Result<(RunningProgram, Run, Option<String>), AppError>
{
    let mut running = game_programs(game_root);
    running.retain(|program| return process_id.is_none_or(|asked| return program.run.process_id == asked));
    if running.is_empty()
    {
        return Err(AppError::Usage(match process_id
        {
            Some(process_id) => format!("no program {process_id} of the game in {} runs", game_root.display()),
            None => format!("the game in {} does not run", game_root.display()),
        }));
    }
    let access = if purpose == Purpose::Change { Access::Change } else { Access::Read };
    let mut opened = Vec::new();
    let mut failure = None;
    for GameProgram { run, name } in &running
    {
        match RunningProgram::open(run.process_id, access)
        {
            Ok(program) =>
            {
                let version = layout.version_of(&program).map(|version| return version.name.clone());
                if version.is_some()
                {
                    return Ok((program, *run, version));
                }
                opened.push((program, *run));
            }
            Err(why) => failure = Some(format!("{name}: {why}")),
        }
    }
    if opened.len() > 1
    {
        let ids: Vec<String> = running.iter().map(|program| return format!("{} ({})", program.run.process_id, program.name)).collect();
        return Err(AppError::Usage(format!("several programs of the game run; say which one with --program: {}", ids.join(", "))));
    }
    let (program, run) = opened.pop().ok_or_else(|| {
        return AppError::Tool(failure.unwrap_or_else(|| return "the program of the game cannot be opened".to_string()));
    })?;
    return Ok((program, run, None));
}

fn watched_from_inside(program: &RunningProgram, guard: &Guard) -> Option<String>
{
    let loaded = program.modules().iter().find(|module| {
        return guard.modules.iter().any(|watcher| return watcher.eq_ignore_ascii_case(&module.name));
    })?;
    return Some(permission::watched_by(&loaded.name));
}
