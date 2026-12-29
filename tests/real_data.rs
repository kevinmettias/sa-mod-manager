//! Opt-in end-to-end acceptance checks against copies of the owner's real
//! saves and the games' own files. What a check expects comes from the save
//! itself: the game's own counters and completion figure. Every check skips
//! and says why when its environment variables are not set; no save, image or
//! screenshot is ever committed.
//!
//! `SA_MOD_MANAGER_REAL_<GAME>_SAVES` names a folder of saves and
//! `SA_MOD_MANAGER_REAL_<GAME>_ROOTS` one or more game folders (separated like
//! `PATH`), for `SA`, `SR2`, `GTA_IV`, `GTA_V` and `SR3`.

mod harness;

use harness::{binary, command_of, temp_root};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many categories of a save are marked at the same time.
const MARKED_AT_ONCE: usize = 4;

/// The scratch folder of one check. It holds copies of real saves, so it goes
/// when the check ends, a failed one included.
struct Scratch
{
    root: PathBuf,
    config: PathBuf,
}

impl Scratch
{
    fn new(name: &str) -> Self
    {
        let root = temp_root(name);
        let config = root.join("manager-config.json");
        let packages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
        let text = serde_json::json!({ "package_roots": [packages] }).to_string();
        fs::write(&config, text).expect("write scratch config");
        return Self { root, config };
    }

    fn command(&self, game_root: &Path, arguments: &[&str]) -> Value
    {
        return self
            .try_command(game_root, arguments)
            .unwrap_or_else(|err| panic!("command {arguments:?} on {} failed:\n{err}", game_root.display()));
    }

    /// What the command prints, or the error it ends with.
    fn try_command(&self, game_root: &Path, arguments: &[&str]) -> Result<Value, String>
    {
        let output = command_of(binary())
            .current_dir(&self.root)
            .env("SA_MOD_MANAGER_CONFIG", &self.config)
            .env("SA_MOD_MANAGER_NO_METADATA_FETCH", "1")
            .env("SA_MOD_MANAGER_LOG_DIR", self.root.join("logs"))
            .env("SA_MOD_MANAGER_STATE_BACKUP_ROOT", self.root.join("state-backups"))
            .env("SA_MOD_MANAGER_GAME_ROOT", game_root)
            .args(arguments)
            .arg("--json")
            .output()
            .expect("run the built manager binary");
        if !output.status.success()
        {
            // A program that was stopped says nothing; its exit code does.
            return Err(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr)));
        }
        return serde_json::from_slice(&output.stdout).map_err(|err| return format!("it did not print JSON: {err}"));
    }
}

impl Drop for Scratch
{
    fn drop(&mut self)
    {
        if let Err(err) = fs::remove_dir_all(&self.root)
        {
            eprintln!("could not remove {}: {err}", self.root.display());
        }
    }
}

/// One save of a game, read by the built program from a game folder.
struct Checked<'a>
{
    scratch: &'a Scratch,
    game_root: &'a Path,
    save: &'a Path,
    layout: Value,
    progress: Value,
}

impl Checked<'_>
{
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn field(&self, path: &str) -> &Value
    {
        return self
            .layout["fields"]
            .as_array()
            .and_then(|fields| return fields.iter().find(|field| return field["path"] == path))
            .map(|field| return &field["value"])
            .unwrap_or_else(|| panic!("{} has no field `{path}`", self.save.display()));
    }

    fn number(&self, path: &str) -> f64
    {
        return self
            .field(path)
            .as_f64()
            .unwrap_or_else(|| panic!("{}: `{path}` is no number", self.save.display()));
    }

    /// The numbers one field has over all elements of an array of the layout.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn elements(&self, array: &str, field: &str) -> Vec<i64>
    {
        let start = format!("{array}[");
        let end = format!("].{field}");
        return self
            .layout["fields"]
            .as_array()
            .expect("layout fields")
            .iter()
            .filter(|entry| {
                let path = entry["path"].as_str().unwrap_or_default();
                return path.starts_with(&start) && path.ends_with(&end);
            })
            .filter_map(|entry| return entry["value"].as_i64())
            .collect();
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn categories(&self) -> &Vec<Value>
    {
        return self.progress["categories"].as_array().expect("progress categories");
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn category_ids(&self) -> Vec<String>
    {
        return self.categories().iter().filter_map(|entry| return entry["id"].as_str().map(str::to_string)).collect();
    }

    fn has_category(&self, id: &str) -> bool
    {
        return self.categories().iter().any(|category| return category["id"] == id);
    }

    fn count(&self, category: &str, figure: &str) -> u64
    {
        return self
            .categories()
            .iter()
            .find(|entry| return entry["id"] == category)
            .and_then(|entry| return entry[figure].as_u64())
            .unwrap_or_else(|| panic!("{}: no `{figure}` for `{category}`", self.save.display()));
    }

    /// Every item of every category is done, missing or unknown, and only one of them.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_figures_add_up(&self)
    {
        for category in self.categories()
        {
            let id = category["id"].as_str().expect("a category id");
            let sum: u64 = ["done", "missing", "unknown"].iter().map(|figure| return self.count(id, figure)).sum();
            assert_eq!(sum, self.count(id, "total"), "{}: {id}", self.save.display());
        }
    }

    /// Whatever is done in a real save could be done by then, as the package
    /// tells the story; else a rule of the package is wrong.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_story_holds(&self)
    {
        let story = &self.progress["story"];
        if story.is_null()
        {
            return;
        }
        assert!(story["done_too_early"].is_null(), "{}: {}", self.save.display(), story["done_too_early"]);
        let items = story["items"].as_object().expect("the items of the story");
        // What follows an item of which the save says nothing cannot be told either.
        let is_told = |key: &str| {
            let category = key.split_once('/').map_or(key, |(category, _)| return category);
            return self.count(category, "unknown") == 0;
        };
        let unsaid = items.iter().filter(|(key, item)| return item["state"] == "unsaid" && is_told(key));
        let unsaid: Vec<&String> = unsaid.map(|(key, _)| return key).collect();
        assert!(unsaid.is_empty(), "{}: {unsaid:?}", self.save.display());
    }

    /// Every skill has its level in a real save, and is trained or on its way.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_skills_hold(&self)
    {
        let skills: Vec<&Value> = self.progress["skills"].as_array().into_iter().flatten().collect();
        // A friend who is not there yet has no level.
        let has_level = skills.iter().any(|skill| return skill["level"].is_number());
        assert!(skills.is_empty() || has_level, "{}: {skills:?}", self.save.display());
        for skill in skills
        {
            let (level, max) = (skill["level"].as_f64(), skill["max"].as_f64());
            let is_done = level.zip(max).map(|(level, max)| return level >= max);
            let goes_on = !skill["now"].is_null() || !skill["later"].is_null();
            assert!(is_done == Some(true) || goes_on, "{}: {skill}", self.save.display());
        }
    }

    /// The values a player looks for are there, and what stands for a name in
    /// the save has one. A package need not name any.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_values_have_names(&self)
    {
        let (save, game) = (self.save.display().to_string(), self.game_root.display().to_string());
        let read = match self.scratch.try_command(self.game_root, &["saves", "values", &save, "--game", &game])
        {
            Ok(read) => read,
            Err(error) if error.contains("names no values") => return eprintln!("{save}: {error}"),
            Err(error) => panic!("the values of {save}: {error}"),
        };
        let values = read["groups"].as_array().expect("groups").iter().flat_map(|group| return group["values"].as_array().expect("values"));
        let fields: Vec<&Value> = values.flat_map(|value| return value["fields"].as_array().expect("fields")).collect();
        assert!(fields.len() > 10, "{save}: only {} values", fields.len());
        let unnamed: Vec<&&Value> = fields.iter().filter(|field| return field["names"].is_array() && field["called"].is_null()).collect();
        assert!(unnamed.is_empty(), "{save}: {unnamed:?}");
    }

    /// The done items of a category are as many as the game itself counted.
    fn assert_done_equals(&self, category: &str, counter: &str)
    {
        let done = self.count(category, "done");
        assert_same(done, self.number(counter), &format!("{}: {category}", self.save.display()));
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_checksum(&self)
    {
        assert_eq!(self.layout["checksum"]["verified"], true, "{}", self.save.display());
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_game_percent(&self, expected: f64, tolerance: f64)
    {
        let shown = self.progress["game_percent"]
            .as_f64()
            .unwrap_or_else(|| panic!("{} shows no completion figure", self.save.display()));
        assert!(
            (shown - expected).abs() <= tolerance,
            "{}: the save says {expected}%, the checklist {shown}%",
            self.save.display()
        );
    }

    /// What the categories add to the game's own percentage comes to the figure
    /// the game wrote, which can be without its decimals.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_gains_add_up(&self, tolerance: f64)
    {
        let categories = self.progress["categories"].as_array().expect("categories");
        let sum = |part: &str| -> f64 { categories.iter().filter_map(|category| return category["game_gain"][part].as_f64()).sum() };
        let shown = self.progress["game_percent"].as_f64().expect("a completion figure");
        assert!((sum("percent") - 100.0).abs() < 0.001, "{}: {} in all", self.save.display(), sum("percent"));
        assert!((sum("reached") - shown).abs() <= tolerance, "{}: {} beside {shown}", self.save.display(), sum("reached"));
    }

    /// The categories a game counts carry its own weights, so the checklist is
    /// complete exactly when the game says 100%, and never before.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_complete_as_the_game_says(&self, stored: f64)
    {
        let ours = self.progress["true_percent_by_category"].as_f64().expect("a percentage by category");
        assert_eq!(
            ours > 99.999,
            stored > 99.999,
            "{}: the checklist is {ours}% done, the game says {stored}%",
            self.save.display()
        );
        assert!(
            ours > stored - 0.001,
            "{}: the checklist is {ours}% done, below the {stored}% of the game",
            self.save.display()
        );
    }

    /// Mark every category done, and then not done, each in a copy of the save. What
    /// the story does not offer yet is agreed to: here it is about what is written.
    /// The copy must read as asked, with nothing unknown that was known before.
    /// Returns the categories of which nothing can be marked.
    fn assert_marks(&self) -> Vec<String>
    {
        // Each mark is two runs of the program, so a few categories go at once.
        let next = AtomicUsize::new(0);
        let ids = self.category_ids();
        let mut fixed: Vec<String> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..MARKED_AT_ONCE)
                .map(|_| {
                    return scope.spawn(|| {
                        let mine = std::iter::from_fn(|| return ids.get(next.fetch_add(1, Ordering::Relaxed)));
                        return mine.filter(|id| return !self.can_be_marked(id)).cloned().collect::<Vec<String>>();
                    });
                })
                .collect();
            return workers.into_iter().flat_map(|worker| return worker.join().expect("every mark reads as asked")).collect();
        });
        fixed.sort_by_key(|id| return ids.iter().position(|other| return other == id));
        return fixed;
    }

    /// Whether a category that has items could be marked one way or the other.
    fn can_be_marked(&self, id: &str) -> bool
    {
        let [missing, done] = ["missing", "done"].map(|figure| return self.count(id, figure));
        let ways = [("--done", missing, "missing"), ("--not-done", done, "done")];
        let marked = ways.map(|(way, items, figure)| return items > 0 && self.marks_leave_fewer(id, way, figure));
        return (missing, done) == (0, 0) || marked.contains(&true);
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    /// Mark all of `category` one way. False when the program says that none of
    /// its items can be; any other failure fails the check.
    fn marks_leave_fewer(&self, category: &str, way: &str, figure: &str) -> bool
    {
        let source = self.save.display().to_string();
        // The name tells what the file is, and the files beside it are read with it.
        let folder = self.scratch.root.join(format!("marked-{category}{way}"));
        fs::create_dir_all(&folder).expect("create a folder for the marked copy");
        let beside = fs::read_dir(self.save.parent().expect("a save lies in a folder")).expect("list the saves");
        for path in beside.flatten().map(|entry| return entry.path()).filter(|path| return path != self.save)
        {
            fs::copy(&path, folder.join(path.file_name().expect("a file name"))).expect("copy a file beside the save");
        }
        let copy = folder.join(self.save.file_name().expect("a file name"));
        let output = copy.display().to_string();
        let game = self.game_root.display().to_string();
        let risks = format!("{category}/*");
        let arguments = ["saves", "mark", &source, way, category, "--accept-risk", &risks, "--output", &output, "--game", &game];
        if let Err(refusal) = self.scratch.try_command(self.game_root, &arguments)
        {
            assert!(refusal.contains("can be marked"), "{source}: {category} {way}: {refusal}");
            fs::remove_dir_all(&folder).expect("remove the folder for the marked copy");
            return false;
        }
        let marked = Checked {
            scratch: self.scratch,
            game_root: self.game_root,
            save: &copy,
            layout: Value::Null,
            progress: self.scratch.command(self.game_root, &["progress", &output]),
        };
        assert!(marked.count(category, figure) < self.count(category, figure), "{source}: {category} {way}");
        for other in self.categories()
        {
            let id = other["id"].as_str().expect("a category id");
            assert_eq!(marked.count(id, "unknown"), self.count(id, "unknown"), "{source}: {category} {way}: {id}");
        }
        fs::remove_dir_all(&folder).expect("remove the marked copy");
        return true;
    }

    /// Check the places that are no items: how many of each kind there are, by the names
    /// that the package gives them.
    fn assert_places(&self, expected: &[(&str, usize)])
    {
        let save = self.save.display().to_string();
        let found = self.scratch.command(self.game_root, &["map", &save, "--places"]);
        let kinds = found.get("kinds").and_then(serde_json::Value::as_array).expect("kinds of places");
        for (name, count) in expected
        {
            let kind = kinds.iter().find(|kind| return kind["name"] == *name);
            let places = kind.and_then(|kind| return kind["places"].as_array()).map_or(0, Vec::len);
            assert_eq!(places, *count, "{save}: {name}");
        }
    }

    /// Read the map and check its picture, that at least `placed` items have a
    /// place, and that no more than `unplaced` of the mapped ones have none.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn assert_map(&self, smallest_side: u64, placed: usize, unplaced: usize)
    {
        let save = self.save.display().to_string();
        let map = self.scratch.command(self.game_root, &["map", &save]);
        for side in ["width", "height"]
        {
            let pixels = map["image"][side].as_u64().unwrap_or(0);
            assert!(pixels >= smallest_side, "{save}: map {side} is {pixels}: {}", map["notes"]);
        }
        let shown = map["markers"].as_array().expect("map markers");
        let without = shown.iter().filter(|marker| return !marker["world"].is_array()).count();
        let with = shown.len() - without;
        assert!(with >= placed, "{save}: {with} items have a place, not {placed}: {}", map["notes"]);
        // The user's own map file can add layers that leave out some of their items, and it
        // may be the file of another install of the same game.
        let borrowed = map["notes"].to_string().contains("the map file of your other install");
        if !borrowed && !self.game_root.join(".sa-mod-manager/map/map.toml").is_file()
        {
            assert!(without <= unplaced, "{save}: {without} markers have no place: {}", map["notes"]);
        }
        let players = map["players"].as_array().map_or(0, Vec::len);
        assert!(shown.is_empty() || players > 0, "{save}: the map does not show where the player saved");
        // The districts of GTA V are the user's own to add, like its places.
        let named = shown.iter().filter(|marker| return marker["area"].is_string()).count();
        assert!(placed == 0 || named * 20 >= with * 19, "{save}: only {named} of {with} places lie in a district");
        eprintln!("{save}: {players} player(s), {named} of {with} places in a district");
        if shown.is_empty()
        {
            let explains = map["notes"].as_array().is_some_and(|notes| return !notes.is_empty());
            assert!(explains, "{save}: a map without markers must say why");
        }
    }
}

fn assert_same(count: u64, stored: f64, what: &str)
{
    let count = f64::from(u32::try_from(count).expect("a small count"));
    assert!((count - stored).abs() < 0.001, "{what}: {count} done, the game counted {stored}");
}

fn variable(game: &str, kind: &str) -> Option<std::ffi::OsString>
{
    return std::env::var_os(format!("SA_MOD_MANAGER_REAL_{game}_{kind}"))
        .filter(|value| return !value.is_empty());
}

/// Run `check` on every save of a game, for every game folder given.
fn check_saves(game: &str, is_save: impl Fn(&str) -> bool, check: impl Fn(&Checked<'_>))
{
    let (Some(folder), Some(roots)) = (variable(game, "SAVES"), variable(game, "ROOTS")) else
    {
        eprintln!(
            "real_data {game}: skipped (set SA_MOD_MANAGER_REAL_{game}_SAVES and SA_MOD_MANAGER_REAL_{game}_ROOTS)"
        );
        return;
    };
    let folder = PathBuf::from(folder);
    let scratch = Scratch::new(&format!("real-data-{}", game.to_ascii_lowercase()));
    let copies = scratch.root.join("saves");
    fs::create_dir_all(&copies).expect("create the folder for copies");
    let mut saves = Vec::new();
    let entries = fs::read_dir(&folder).unwrap_or_else(|err| panic!("read {}: {err}", folder.display()));
    // The files beside the saves come along: a checklist may read them.
    for path in entries.flatten().map(|entry| return entry.path()).filter(|path| return path.is_file())
    {
        let name = path.file_name().expect("a file has a name").to_string_lossy().into_owned();
        let copy = copies.join(&name);
        fs::copy(&path, &copy).expect("copy a real save for reading");
        if is_save(&name.to_ascii_lowercase())
        {
            saves.push(copy);
        }
    }
    saves.sort();
    assert!(!saves.is_empty(), "no save of {game} in {}", folder.display());
    let mut checked = 0usize;
    let mut marked = std::collections::BTreeSet::new();
    for game_root in std::env::split_paths(&roots).filter(|root| return !root.as_os_str().is_empty())
    {
        for save in &saves
        {
            let argument = save.display().to_string();
            // Every save command reads the save with the files of the game it
            // names, whatever the default game folder is.
            let named = game_root.display().to_string();
            scratch.command(&scratch.root, &["saves", "inspect", &argument, "--game", &named]);
            let read = Checked {
                scratch: &scratch,
                game_root: &game_root,
                save,
                layout: scratch.command(&game_root, &["saves", "layout", &argument]),
                progress: scratch.command(&game_root, &["progress", &argument]),
            };
            read.assert_figures_add_up();
            read.assert_story_holds();
            read.assert_skills_hold();
            read.assert_values_have_names();
            check(&read);
            // Up to a hundred runs of the program, so one save stands for all with its checklist.
            if marked.insert(read.category_ids())
            {
                eprintln!("{argument}: nothing can be marked in {:?}", read.assert_marks());
            }
            checked = checked.saturating_add(1);
        }
    }
    eprintln!("real_data {game}: {checked} save(s) checked");
}

#[test]
fn saints_row_2_checklists_agree_with_the_games_own_figures()
{
    check_saves("SR2", |name| return name.ends_with(".bbsave"), |save| {
        save.assert_checksum();
        save.assert_game_percent(save.number("progress.percent_complete"), 0.0);
        save.assert_gains_add_up(1.0);
        for (category, total) in [("cds", 50), ("tags", 50), ("missions", 44), ("strongholds", 14), ("stores", 90)]
        {
            assert_eq!(save.count(category, "total"), total, "{category}");
            assert_eq!(save.count(category, "unknown"), 0, "{category}");
        }
        // What Gentlemen of the Row adds has a place while the mod is deployed.
        // Seven diversions of four levels each and an activity belong to no place.
        save.assert_map(2048, 810, 29);
        save.assert_places(&[("Pimp canes", 3)]);
    });
}

#[test]
fn gta_san_andreas_awards_add_up_to_the_games_own_progress()
{
    const AWARDS: [&str; 16] = [
        "missions_los_santos", "missions_badlands", "missions_san_fierro", "missions_desert",
        "missions_las_venturas", "missions_return", "races", "schools", "vehicle_jobs", "assets",
        "challenges", "gyms", "shooting_range", "export_lists", "properties", "collection_awards",
    ];
    check_saves("SA", |name| return name.starts_with("gtasasf") && name.ends_with(".b"), |save| {
        save.assert_checksum();
        let sum = |figure: &str| return AWARDS.iter().map(|id| return save.count(id, figure)).sum::<u64>();
        assert_same(sum("done"), save.number("stats.float[0]"), "progress points");
        assert_same(sum("total"), save.number("stats.float[1]"), "possible points");
        save.assert_game_percent(save.number("stats.float[0]") / save.number("stats.float[1]") * 100.0, 0.01);
        save.assert_gains_add_up(0.01);
        save.assert_done_equals("oysters", "stats.int[123]");
        save.assert_done_equals("horseshoes", "stats.int[121]");
        save.assert_done_equals("snapshots", "stats.int[111]");
        // The districts of a new game are not won, and count once the wars are open.
        match save.field("gang_wars.enabled") == true
        {
            true => save.assert_done_equals("territories", "stats.int[116]"),
            false => assert_eq!(save.count("territories", "done"), 0, "{}", save.save.display()),
        }
        save.assert_map(1536, 556, 0);
        save.assert_places(&[("Pool tables", 5), ("Arcade machines", 22), ("Lowrider meet", 1), ("Buildings to enter", 177), ("Lifts and ways to a roof", 7), ("Weapons", 184), ("Parachutes", 8)]);
    });
}

#[test]
fn gta_iv_checklists_belong_to_the_game_or_episode_that_wrote_the_save()
{
    const BASE_GAME: f64 = 65055.0;
    const LOST_AND_DAMNED: f64 = 39279.0;
    check_saves("GTA_IV", |name| return name.starts_with("sgta4"), |save| {
        save.assert_checksum();
        let written_by = save.number("header.globals_size");
        let is_from = |size: f64| return (written_by - size).abs() < 0.5;
        let (statistics, table, story, missions) = if is_from(BASE_GAME)
        {
            ("stats", "completion", "story_missions", 86)
        }
        else if is_from(LOST_AND_DAMNED)
        {
            ("stats.tlad", "completion.tlad", "tlad_story_missions", 22)
        }
        else
        {
            ("stats.tbogt", "completion.tbogt", "tbogt_story_missions", 25)
        };
        for id in ["story_missions", "tlad_story_missions", "tbogt_story_missions"]
        {
            assert_eq!(save.has_category(id), id == story, "{}: {id}", save.save.display());
        }
        let stored = save.number(&format!("{statistics}.game_progress"));
        save.assert_game_percent(stored, 0.01);
        save.assert_gains_add_up(0.01);
        // The game's own table of what counts must add up to its percentage.
        let own_table: f64 = (0..8)
            .map(|index| {
                let value = |name| save.number(&format!("{table}.category[{index}].{name}"));
                let total = value("total");
                return if total > 0.0 { value("weight") * value("done") / total } else { 0.0 };
            })
            .sum();
        assert!(
            (own_table - stored).abs() < 0.001,
            "{}: the completion table gives {own_table}, the game says {stored}",
            save.save.display()
        );
        assert_eq!(save.count(story, "total"), missions, "{}", save.save.display());
        save.assert_done_equals(story, &format!("{table}.category[0].done"));
        save.assert_complete_as_the_game_says(stored);
        if is_from(BASE_GAME)
        {
            save.assert_done_equals("most_wanted", "stats.most_wanted_completed");
            save.assert_done_equals("pigeons", "stats.pigeons_exterminated");
            save.assert_done_equals("unique_stunt_jumps", "stats.unique_stunt_jumps_completed");
            save.assert_done_equals("car_thefts", "stats.cars_sold_to_stevie");
            save.assert_done_equals("exotic_exports", "stats.exotic_exports_done");
            save.assert_done_equals("bridges", "stats.bridges_flown_under");
            // A date that ends at her door has no place of its own.
            save.assert_map(1024, 536, 1);
            save.assert_places(&[("Weapons", 120), ("First aid", 57), ("Body armour", 40)]);
            return;
        }
        let episode = if is_from(LOST_AND_DAMNED) { "tlad" } else { "tbogt" };
        save.assert_done_equals(&format!("{episode}_seagulls"), &format!("{statistics}.seagulls"));
        save.assert_done_equals(&format!("{episode}_bridges"), "stats.bridges_flown_under");
        // The racers and the card game of The Lost have none either.
        let (placed, unplaced) = if episode == "tlad" { (208, 3) } else { (254, 1) };
        save.assert_map(1024, placed, unplaced);
    });
}

#[test]
fn gta_v_checklists_agree_with_the_percentage_in_the_saves_title()
{
    check_saves("GTA_V", |name| return name.starts_with("sgta5") && !name.ends_with(".bak"), |save| {
        // The package declares no checksum for the file: the codec checks the
        // title's and the body's own, and only a decrypted body shows this.
        assert_eq!(save.field("psint.magic"), "PSIN");
        let title = save.field("header.title").as_str().expect("a title");
        let percent = title_percentage(title).unwrap_or_else(|| panic!("no percentage in `{title}`"));
        save.assert_game_percent(percent, 0.051);
        // Before the fourteenth random event each adds a little less than its part.
        save.assert_gains_add_up(0.4);
        for (category, total) in [
            ("missions", 69), ("hobbies", 42), ("strangers", 20), ("random-events", 60),
            ("under-the-bridge", 53), ("optional-jobs", 20), ("optional-friends", 2),
            ("optional-strangers", 38), ("gold-strangers", 41), ("gold-rampages", 5),
            ("gold-flight-school", 12), ("first-places", 9), ("properties", 16),
            ("peyote-plants", 27), ("murder-mystery", 7), ("sale-signs", 15), ("parachute-jumps", 13),
            ("stock-car-races", 5), ("plane-trials", 5), ("gold-plane-trials", 5), ("feats", 17),
            ("director-story", 27), ("director-crew", 13), ("director-special", 12), ("director-animals", 21),
            ("director-places", 27), ("bail-alive", 4), ("vehicle-homes", 12), ("hold-ups", 19),
        ]
        {
            assert_eq!(save.count(category, "total"), total, "{category}");
            assert_eq!(save.count(category, "unknown"), 0, "{category}");
        }
        save.assert_done_equals("random-events", "progress.random_events_done");
        save.assert_done_equals("under-the-bridge", "progress.bridges_done");
        // The preparations of a heist approach are listed once the save has it.
        assert!((64..=75).contains(&save.count("gold-missions", "total")));
        assert_eq!(save.count("gold-missions", "unknown"), 0);
        // Those of the approaches and endings that were not played are left out.
        assert!((280..=318).contains(&save.count("objectives", "total")));
        assert_eq!(save.count("objectives", "unknown"), 0);
        let missions = save.elements("results.missions", "result");
        let strangers = save.elements("results.strangers", "result");
        let rampages = save.elements("results.medals", "result").into_iter().take(5);
        assert_eq!((missions.len(), strangers.len()), (80, 63));
        let golds = missions.into_iter().chain(strangers).filter(|result| return *result >= 100).count();
        let golds = golds.saturating_add(rampages.filter(|medal| return *medal == 3).count());
        let golds = u64::try_from(golds).expect("a small count");
        assert_same(golds, save.number("counters.mission_golds"), "gold medals");
        save.assert_map(2048, 0, 0);
    });
}

fn title_percentage(title: &str) -> Option<f64>
{
    let (_, rest) = title.rsplit_once('(')?;
    let (percent, _) = rest.split_once('%')?;
    return percent.trim().parse::<f64>().ok();
}

#[test]
fn saints_row_3_saves_verify_and_show_a_checklist()
{
    check_saves("SR3", |name| return name.ends_with(".sr3s_pc"), |save| {
        save.assert_checksum();
        for (category, total) in [
            ("missions", 29), ("crew-missions", 23), ("activities", 56), ("stores", 64), ("gang-operations", 32),
            ("survivals", 26), ("cribs", 10), ("hoods", 18), ("collectibles", 80), ("stunt-jumps", 63),
            ("barnstorming", 50), ("homies", 28), ("assassinations", 36), ("vehicle-thefts", 30), ("challenges", 41),
            ("upgrades", 118), ("weapon-upgrades", 22), ("stronghold-upgrades", 6), ("tower", 2), ("genki-bowl", 14), ("gangstas-in-space", 3),
            ("trouble-with-clones", 3),
        ]
        {
            assert_eq!(save.count(category, "total"), total, "{}: {category}", save.save.display());
            assert_eq!(save.count(category, "unknown"), 0, "{}: {category}", save.save.display());
        }
        // The save counts the targets of each list and the vehicles of each shop itself.
        for (category, array, counter) in
            [("assassinations", "assassinations", "done"), ("vehicle-thefts", "vehicle_thefts", "delivered")]
        {
            let counted: i64 = save.elements(array, counter).into_iter().sum();
            assert_eq!(i64::try_from(save.count(category, "done")), Ok(counted), "{}: {category}", save.save.display());
        }
        // What the save lists one by one it also counts elsewhere.
        for (category, counter) in [
            ("hoods", "challenges[10].count"), ("gang-operations", "challenges[38].count"),
            ("survivals", "challenges[39].count"), ("collectibles", "collectibles.count"),
            ("stunt-jumps", "stats.jumps_found"), ("barnstorming", "stats.aerial_stunts_found"),
        ]
        {
            let listed = u32::try_from(save.count(category, "done")).map(f64::from);
            assert_eq!(listed, Ok(save.number(counter)), "{}: {category}", save.save.display());
        }
        // A challenge stops counting when it is done, and the statistic goes on.
        for (statistic, challenge) in [("compliments", 36), ("gang_members_taunted", 16)]
        {
            let counted = save.number(&format!("challenges[{challenge}].count"));
            assert!(save.number(&format!("statistics.{statistic}")) >= counted, "{}: {statistic}", save.save.display());
        }
        // A block of the city belongs to the Saints once what stands on it is done; on two of them
        // that is a crib which is for sale, and they are the first two of their list.
        let blocks: i64 = save.elements("city_block", "taken").into_iter().sum();
        let bought: i64 = save.elements("crib", "level").into_iter().take(2).sum();
        let taken: u64 = ["stores", "activities", "gang-operations"].iter().map(|id| return save.count(id, "done")).sum();
        assert_eq!(i64::try_from(taken).map(|taken| return taken.saturating_add(bought)), Ok(blocks), "{}", save.save.display());
    });
}
