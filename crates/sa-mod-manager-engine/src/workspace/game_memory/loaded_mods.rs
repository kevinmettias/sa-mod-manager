//! Which plugins of the mods the running game has really loaded, and why the others may be missing.
//!
//! That a file is in its place says little: a loader can be missing, a plugin can be made for another kind of program,
//! or need a library that is not on this computer. Then the game runs as if the mod were not there, and says nothing.

use super::GameMemory;
use super::changed_code::{Author, author_of};
use crate::prelude::{BTreeMap, BTreeSet, Path, PathBuf, fs};
use crate::workspace::compat::mods_of_files;
use crate::workspace::cow::environment_root;
use crate::workspace::run_plan::collect_played_files;
use crate::workspace::plugin_libraries::{WindowsFolders, needs_in};
use crate::workspace::preflight::plugins_to_load;
use crate::workspace::read_active_profile;
use sa_mod_manager_live_memory::space::{Module, Space, Width};

/// A plugin that the game should have loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plugin
{
    /// Relative to the folder of the game, lowercased.
    pub file: String,
    /// The mod of the active profile that it is from. Without one somebody put it there by hand.
    pub mod_id: Option<String>,
    pub is_loaded: bool,
    /// What keeps it from being loaded, as far as the files tell.
    pub reasons: Vec<String>,
}

/// Another file that is loaded and is neither a plugin nor a part of Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherFile
{
    pub path: String,
    pub from: Author,
}

/// What a look into the running game found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedMods
{
    /// Those that are missing first.
    pub plugins: Vec<Plugin>,
    /// Those that are not of the game first.
    pub others: Vec<OtherFile>,
}

impl LoadedMods
{
    #[must_use]
    pub fn count_loaded(&self) -> usize
    {
        return self.plugins.iter().filter(|plugin| return plugin.is_loaded).count();
    }

    /// Not a single plugin is there, so it is the loader that is missing, and not one of them.
    #[must_use]
    pub fn is_loader_missing(&self) -> bool
    {
        return !self.plugins.is_empty() && self.count_loaded() == 0;
    }
}

impl GameMemory
{
    /// Compare what the active profile should have loaded with what is in the memory of the game.
    #[must_use]
    pub fn loaded_mods(&self) -> LoadedMods
    {
        let profile = read_active_profile(&self.game_root);
        let mods = mods_of_files(&self.game_root, &profile).unwrap_or_default();
        let homes = [environment_root(&self.game_root, &profile), self.game_root.clone()];
        let played = collect_played_files(&self.game_root, &profile).unwrap_or_default();
        let sources = played.into_iter().filter_map(|placement| {
            let target = placement.destination.strip_prefix(&self.game_root).ok()?.to_string_lossy().replace('\\', "/").to_lowercase();
            return Some((target, placement.source));
        }).collect();
        let found = Found { modules: self.program.modules(), width: self.program.width(), homes: &homes, sources, windows: WindowsFolders::of_this_computer() };
        return found.compare(&plugins_to_load(&self.game_root, &mods), &mods);
    }
}

struct Found<'f>
{
    /// The program itself first.
    modules: &'f [Module],
    width: Width,
    /// The folders the game may run from, the innermost first.
    homes: &'f [PathBuf],
    /// Where the files of the mods are kept. A run can lay them over the folder of the game without putting them there.
    sources: BTreeMap<String, PathBuf>,
    /// Nothing on another system, where nobody can tell which libraries there are.
    windows: Option<WindowsFolders>,
}

impl Found<'_>
{
    fn compare(&self, wanted: &BTreeMap<String, Option<String>>, mods: &BTreeMap<String, String>) -> LoadedMods
    {
        // A loader may load a copy from another folder, so the name of the file has to do.
        let loaded: BTreeSet<String> = self.modules.iter().map(|module| return module.name.to_lowercase()).collect();
        let name_of = |file: &str| return file.rsplit('/').next().unwrap_or(file).to_string();
        let in_place = |file: &String| return self.homes.iter().map(|home| return home.join(file)).find(|path| return path.is_file());
        // One that is loaded and lies in no folder of the game shows that this run lays the mods over it.
        let is_laid_over = wanted.keys().any(|file| return loaded.contains(&name_of(file)) && in_place(file).is_none());
        let mut plugins: Vec<Plugin> = wanted.iter().map(|(file, against)| {
            let is_loaded = loaded.contains(&name_of(file));
            let mut reasons = Vec::new();
            if !is_loaded
            {
                let path = in_place(file).or_else(|| return self.sources.get(file).filter(|_| return is_laid_over).cloned());
                let bytes = path.as_ref().and_then(|path| return fs::read(path).ok());
                reasons = self.reasons(path.as_deref(), bytes.as_deref(), against.as_deref(), &loaded);
            }
            return Plugin { file: file.clone(), mod_id: mods.get(file).cloned(), is_loaded, reasons };
        }).collect();
        plugins.sort_by_key(|plugin| return plugin.is_loaded);
        let of_plugins: BTreeSet<String> = plugins.iter().map(|plugin| return name_of(&plugin.file)).collect();
        let is_other = |module: &&Module| {
            return !of_plugins.contains(&module.name.to_lowercase()) && !self.windows.as_ref().is_some_and(|windows| return windows.is_of_windows(Path::new(&module.path)));
        };
        let mut others: Vec<OtherFile> = self.modules.iter().skip(1).filter(is_other).map(|module| return OtherFile { path: module.path.clone(), from: author_of(module, self.homes, mods) }).collect();
        others.sort_by_key(|other| return !matches!(other.from, Author::Outside { .. }));
        return LoadedMods { plugins, others };
    }

    fn reasons(&self, path: Option<&Path>, bytes: Option<&[u8]>, against: Option<&str>, loaded: &BTreeSet<String>) -> Vec<String>
    {
        let Some((path, bytes)) = path.zip(bytes) else
        {
            return vec!["the file is not in the folder of the game, so the game was started without it".to_string()];
        };
        let Some(needs) = needs_in(bytes) else
        {
            return vec!["the file is damaged: Windows would not take it for a library".to_string()];
        };
        let is_game_64_bit = self.width == Width::Bits64;
        if needs.is_64_bit != is_game_64_bit
        {
            let bits = |is_64_bit: bool| return if is_64_bit { 64 } else { 32 };
            return vec![format!("it is made for programs of {} bits, and the game has {}", bits(needs.is_64_bit), bits(is_game_64_bit))];
        }
        let mut reasons: Vec<String> = against.map(str::to_string).into_iter().collect();
        let Some(windows) = &self.windows else
        {
            return reasons;
        };
        let is_here = |library: &String| {
            return loaded.contains(&library.to_lowercase())
                || path.parent().into_iter().chain(self.homes.iter().map(PathBuf::as_path)).any(|folder| return folder.join(library).is_file())
                || windows.has(library, needs.is_64_bit);
        };
        reasons.extend(needs.libraries.iter().filter(|library| return !is_here(library)).map(|library| return format!("it needs {library}, which is not on this computer")));
        return reasons;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use crate::workspace::plugin_libraries::tests::program_that_needs;

    #[test]
    fn what_keeps_a_plugin_from_being_loaded_is_told()
    {
        let root = test_fixture_root("loaded-mods");
        fs::create_dir_all(root.join("plugins")).expect("a folder");
        let good = [b"MZ".as_slice(), program_that_needs(&[]).get(2..).expect("more than two bytes")].concat();
        let wanting = [b"MZ".as_slice(), program_that_needs(&["no-such-one.dll", "There.asi"]).get(2..).expect("more than two bytes")].concat();
        for (name, bytes) in [("good.asi", good.as_slice()), ("plugins/wanting.asi", &wanting), ("broken.asi", b"MZ and no more"), ("there.asi", &good), ("plugins/unread.asi", &good)]
        {
            fs::write(root.join(name), bytes).expect("a file");
        }
        let module = |name: &str, path: PathBuf| return Module { name: name.to_string(), path: path.to_string_lossy().into_owned(), base: 0, size: 1 };
        let modules = [
            module("game.exe", root.join("game.exe")),
            module("There.ASI", PathBuf::from("elsewhere/There.ASI")),
            module("sound.dll", root.join("sound.dll")),
            module("overlay.dll", PathBuf::from("elsewhere/overlay.dll")),
        ];
        let mut wanted: BTreeMap<String, Option<String>> = ["good.asi", "plugins/wanting.asi", "broken.asi", "there.asi", "gone.asi"].map(|file| return (file.to_string(), None)).into();
        wanted.insert("plugins/unread.asi".to_string(), Some("nobody reads it".to_string()));
        let mods = BTreeMap::from([("plugins/wanting.asi".to_string(), "a-mod".to_string())]);
        let of_mods = root.join("of-mods");
        fs::create_dir_all(&of_mods).expect("the folder of a mod");
        fs::write(of_mods.join("gone.asi"), b"MZ and no more").expect("a file");
        let sources = || return BTreeMap::from([("gone.asi".to_string(), of_mods.join("gone.asi"))]);
        let look = |width: Width| return Found { modules: &modules, width, homes: std::slice::from_ref(&root), sources: sources(), windows: WindowsFolders::of_this_computer() }.compare(&wanted, &mods);
        let found = look(Width::Bits32);
        let of = |found: &LoadedMods, file: &str| return found.plugins.iter().find(|plugin| return plugin.file == file).cloned().expect("it is told");
        assert_eq!((found.plugins.len(), found.count_loaded(), found.is_loader_missing()), (6, 1, false), "{found:?}");
        assert_eq!(found.plugins.last().map(|plugin| return plugin.file.as_str()), Some("there.asi"), "those that are missing are first");
        assert!(of(&found, "good.asi").reasons.is_empty(), "the file itself says nothing against it");
        assert_eq!(of(&found, "broken.asi").reasons, ["the file is damaged: Windows would not take it for a library"]);
        assert_eq!(of(&found, "gone.asi").reasons, ["the file is not in the folder of the game, so the game was started without it"]);
        assert_eq!(of(&found, "plugins/unread.asi").reasons, ["nobody reads it"]);
        let missing = of(&found, "plugins/wanting.asi");
        assert_eq!(missing.mod_id.as_deref(), Some("a-mod"));
        if cfg!(windows)
        {
            assert_eq!(missing.reasons, ["it needs no-such-one.dll, which is not on this computer"], "the other one is loaded");
        }
        // The one that is loaded lies no longer in the folder, so this run lays the files over it.
        fs::remove_file(root.join("there.asi")).expect("the file goes away");
        assert_eq!(of(&look(Width::Bits32), "gone.asi").reasons, ["the file is damaged: Windows would not take it for a library"], "the file of the mod is looked at");
        assert_eq!(of(&look(Width::Bits64), "good.asi").reasons, ["it is made for programs of 32 bits, and the game has 64"]);

        let others: Vec<(String, bool)> = found.others.iter().map(|other| return (other.from.name().to_string(), matches!(other.from, Author::Outside { .. }))).collect();
        assert_eq!(others, [("overlay.dll".to_string(), true), ("sound.dll".to_string(), false)], "the game itself is not among them");
        fs::remove_dir_all(&root).expect("the folder goes away");
    }

    #[test]
    fn when_not_one_is_loaded_the_loader_is_missing()
    {
        let plugin = |file: &str, is_loaded: bool| return Plugin { file: file.to_string(), mod_id: None, is_loaded, reasons: Vec::new() };
        let all = |plugins: Vec<Plugin>| return LoadedMods { plugins, others: Vec::new() };
        assert!(all(vec![plugin("a.asi", false), plugin("b.asi", false)]).is_loader_missing());
        assert!(!all(vec![plugin("a.asi", false), plugin("b.asi", true)]).is_loader_missing());
        assert!(!LoadedMods::default().is_loader_missing());
    }
}
