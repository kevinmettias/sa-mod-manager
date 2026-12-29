//! Save-routing smoke tests through the real binary: `route = true` formats
//! use the interpreter for `inspect`, `get` and `patch`, unrouted formats keep
//! the package's built-in reader, and an unloaded package's save format is
//! refused instead of falling back to another game's reader.

// A key that JSON does not have reads as null.
#![allow(clippy::indexing_slicing)]

mod harness;

use harness::*;
use std::fs;
use std::path::PathBuf;

fn repo_packages() -> PathBuf
{
    return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages");
}

fn repo_fixture(relative: &[&str]) -> PathBuf
{
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in relative
    {
        path = path.join(part);
    }
    return path;
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn saves_commands_route_bbsave_through_layout_and_keep_gta_sa_on_the_package_reader()
{
    let root = temp_root("save-routing");
    let sample = root.join("sample.bbsave");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]),
        &sample,
    )
    .expect("copy the SR2 save fixture");
    let gta_save = root.join("progress_fixture.b");
    fs::copy(
        repo_fixture(&["packages", "gta-sa", "fixtures", "progress_fixture.b"]),
        &gta_save,
    )
    .expect("copy the GTA SA save fixture");
    let packages = repo_packages();
    let packages_arg = packages.display().to_string();
    let config_arg = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let inspected = run_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string(), "--json"],
        &env,
    );
    let layout: serde_json::Value =
        serde_json::from_slice(&inspected.stdout).expect("parse the SR2 annotated layout");
    assert_eq!(layout["format"], "bbsave");
    assert_eq!(layout["package"]["id"], "saints-row-2");
    assert_eq!(layout["checksum"]["verified"], true);

    let patched = root.join("patched.bbsave");
    run_with_env(
        &root,
        &[
            "saves",
            "patch",
            &sample.display().to_string(),
            "--set",
            "player.cash=61791.00",
            "--output",
            &patched.display().to_string(),
            "--json",
        ],
        &env,
    );
    let got = run_with_env(
        &root,
        &["saves", "get", &patched.display().to_string(), "player.cash"],
        &env,
    );
    assert_eq!(String::from_utf8_lossy(&got.stdout).trim(), "61791.00");

    // Any two saves of one game are compared field by field, and never two of
    // different games, by their fields or by their bytes.
    let (sample_text, patched_text) = (sample.display().to_string(), patched.display().to_string());
    let differing = run_with_env(&root, &["saves", "diff", &sample_text, &patched_text, "--json"], &env);
    let differing: serde_json::Value = serde_json::from_slice(&differing.stdout).expect("parse the differences");
    let rows = differing["differences"].as_array().expect("a list of differences");
    let cash = rows.iter().find(|row| return row["address"] == "player.cash").expect("the cash differs");
    assert_eq!(cash["right"], "61791.00");
    assert!(rows.len() < 5, "one edit changes the field and what hangs on it: {rows:?}");
    assert_eq!((&differing["named"][0]["name"], &differing["named"][0]["right"]["told"]), (&"Cash".into(), &"$61,791.00".into()));
    let told = |arguments: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, arguments, &env).stdout).into_owned();
    let by_name = told(&["saves", "diff", &sample_text, &patched_text]);
    assert!(by_name.contains("-> $61,791.00") && by_name.contains("--all lists them") && !by_name.contains("player.cash:"), "{by_name}");
    let every_field = told(&["saves", "diff", &sample_text, &patched_text, "--all"]);
    assert!(every_field.contains("-> $61,791.00") && every_field.contains("player.cash:"), "{every_field}");
    let gta_text = gta_save.display().to_string();
    for command in [["saves", "diff", &sample_text, &gta_text].as_slice(), &["saves", "raw", &sample_text, "--diff", &gta_text]]
    {
        let refused = run_failing_with_env(&root, command, &env);
        let refused = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(refused.contains("different games or formats"), "{command:?}: {refused}");
    }
    run_with_env(&root, &["saves", "raw", &sample_text, "--diff", &patched_text], &env);

    let gta_inspected = run_with_env(
        &root,
        &["saves", "inspect", &gta_save.display().to_string(), "--json"],
        &env,
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&gta_inspected.stdout).expect("parse GTA SA metadata");
    assert!(metadata.get("format").is_none(), "GTA SA inspect must not use the layout interpreter: {metadata}");
    assert_eq!(metadata["bytes"], 0x31800);
    assert_eq!(metadata["checksum_ok"], true);
    assert!(metadata.get("save_name").is_some(), "the package reader supplies GTA SA metadata: {metadata}");

    let gta_layout = run_with_env(
        &root,
        &["saves", "layout", &gta_save.display().to_string(), "--json"],
        &env,
    );
    let gta_layout: serde_json::Value =
        serde_json::from_slice(&gta_layout.stdout).expect("parse GTA SA layout");
    assert_eq!(gta_layout["format"], "pc-save");
    assert_eq!(gta_layout["checksum"]["verified"], true);

    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn saves_inspect_refuses_bbsave_when_no_loaded_package_matches_it()
{
    let root = temp_root("save-routing-refusal");
    let sample = root.join("sample.bbsave");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]),
        &sample,
    )
    .expect("copy the SR2 save fixture");
    let empty_packages = root.join("empty-packages");
    fs::create_dir_all(&empty_packages).expect("create empty package root");
    let packages_arg = empty_packages.display().to_string();
    let config_arg = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];

    let refused = run_failing_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string()],
        &env,
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        text.contains("no loaded game package knows a save with the name and size of"),
        "a .bbsave with no package must be refused: {text}"
    );
    assert!(
        text.contains(&packages_arg),
        "the refusal names the configured package root searched: {text}"
    );
    assert!(
        !text.contains("save: ") && !text.contains("version:"),
        "the .bbsave must never fall through to the GTA SA reader: {text}"
    );

    let unloaded = root.join("unloaded-packages");
    let sr2 = unloaded.join("saints-row-2");
    fs::create_dir_all(&sr2).expect("create unloaded package folder");
    fs::copy(
        repo_fixture(&["packages", "saints-row-2", "save-layout.toml"]),
        sr2.join("save-layout.toml"),
    )
    .expect("copy the SR2 save layout without a package manifest");
    let unloaded_arg = unloaded.display().to_string();
    let env_unloaded = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", unloaded_arg.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config_arg.as_str()),
    ];
    let refused = run_failing_with_env(
        &root,
        &["saves", "inspect", &sample.display().to_string()],
        &env_unloaded,
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(
        text.contains("saints-row-2"),
        "the refusal names the package that declares the format: {text}"
    );
    assert!(
        text.contains(&unloaded_arg),
        "the refusal names the package root searched: {text}"
    );

    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn saves_restore_takes_a_snapshot_of_a_moved_folder_only_when_told_to()
{
    let root = temp_root("save-restore-moved");
    let game = root.join("game");
    fs::create_dir_all(&game).expect("create the game folder");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write the executable");
    let [before, after] = ["saves-before", "saves-after"].map(|name| return root.join(name));
    for (folder, body) in [(&before, b"one"), (&after, b"two")]
    {
        fs::create_dir_all(folder).expect("create a save folder");
        fs::write(folder.join("GTASAsf1.b"), body).expect("write a save");
    }
    let packages = repo_packages().display().to_string();
    let config = root.join("manager-config.json").display().to_string();
    let env = [
        ("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()),
        ("SA_MOD_MANAGER_CONFIG", config.as_str()),
    ];
    let game = game.display().to_string();
    let backups = root.join("backups").display().to_string();
    let [before_arg, after_arg] = [&before, &after].map(|folder| return folder.display().to_string());
    let folders = ["--game", game.as_str(), "--save-backup-dir", backups.as_str(), "--save-root"];

    let taken = run_with_env(&root, &[&["saves", "snapshot"], &folders[..], &[before_arg.as_str()]].concat(), &env);
    let taken = String::from_utf8_lossy(&taken.stdout).to_string();
    let snapshot = taken
        .lines()
        .find_map(|line| return line.strip_prefix("snapshot: "))
        .expect("the snapshot is named")
        .trim();
    let restore = [
        &["saves", "restore", snapshot, "--yes", "--force", "--save-backup", "off"],
        &folders[..],
        &[after_arg.as_str()],
    ]
    .concat();

    let refused = run_failing_with_env(&root, &restore, &env);
    let refused = String::from_utf8_lossy(&refused.stderr).to_string();
    for named in [before_arg.as_str(), after_arg.as_str(), "--from-other-folder"]
    {
        assert!(refused.contains(named), "{named} is named: {refused}");
    }
    assert_eq!(fs::read(after.join("GTASAsf1.b")).expect("read the live save"), b"two");

    let restored = run_with_env(&root, &[&restore[..], &["--from-other-folder"]].concat(), &env);
    let restored = String::from_utf8_lossy(&restored.stdout).to_string();
    assert_eq!(fs::read(after.join("GTASAsf1.b")).expect("read the restored save"), b"one");
    // Save backups are off, and the saves it replaced are copied all the same.
    let copy = restored
        .lines()
        .find_map(|line| return line.strip_prefix("pre-restore copy : "))
        .expect("the copy taken first is named")
        .trim();
    let copied = root.join("backups").join(copy).join("GTASAsf1.b");
    assert_eq!(fs::read(copied).expect("read the copy"), b"two");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// The save of a played set.
const PLAYED_SAVE: &str = "played.bbsave";

/// A game folder whose active profile plays the save set `main`, which holds
/// the package's sample save.
struct PlayedSet
{
    root: PathBuf,
    game: PathBuf,
    live: PathBuf,
    packages: String,
    config: String,
}

impl PlayedSet
{
    fn new(name: &str) -> Self
    {
        let played = Self::without_set(name);
        let folder = played.live.display().to_string();
        played.run(&["saves", "set", "create", "main", "--save-root", &folder, "--from-live"]);
        played.run(&["saves", "set", "bind", "played", "main"]);
        return played;
    }

    /// The same game with the saves in the save folder alone.
    fn without_set(name: &str) -> Self
    {
        let root = temp_root(name);
        let game = root.join("game");
        let live = root.join("saves");
        fs::create_dir_all(&live).expect("create the save folder");
        let profiles = game.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).expect("create the profiles folder");
        fs::write(game.join("SR2_pc.exe"), b"exe").expect("write the executable");
        fs::copy(repo_fixture(&["packages", "saints-row-2", "fixtures", "progress_fixture.bbsave"]), live.join(PLAYED_SAVE))
            .expect("copy the sample save");
        let profile = serde_json::json!({
            "version": 1,
            "name": "played",
            "game_root": game.display().to_string(),
            "mods": [],
            "save_policy": { "save_root": live.display().to_string() },
        });
        fs::write(profiles.join("played.json"), profile.to_string()).expect("write the profile");
        fs::write(game.join(".sa-mod-manager").join("active-profile"), "played").expect("choose the profile");
        return Self {
            packages: repo_packages().display().to_string(),
            config: root.join("manager-config.json").display().to_string(),
            root,
            game,
            live,
        };
    }

    fn environment(&self) -> [(&str, &str); 2]
    {
        return [
            ("SA_MOD_MANAGER_PACKAGE_ROOTS", self.packages.as_str()),
            ("SA_MOD_MANAGER_CONFIG", self.config.as_str()),
        ];
    }

    fn run(&self, arguments: &[&str]) -> String
    {
        let output = run_with_env(&self.game, arguments, &self.environment());
        return String::from_utf8_lossy(&output.stdout).into_owned();
    }

    fn json(&self, arguments: &[&str]) -> serde_json::Value
    {
        return serde_json::from_str(&self.run(arguments)).expect("the command prints JSON");
    }

    /// The revisions of the set, the oldest first, and the one it goes on from.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn revisions(&self) -> (Vec<String>, String)
    {
        let index = self.game.join(".sa-mod-manager").join("save-sets").join("main").join("index.json");
        let index: serde_json::Value =
            serde_json::from_slice(&fs::read(index).expect("read the set")).expect("the set is JSON");
        let revisions = index["revisions"].as_array().expect("revisions");
        let ids = revisions.iter().map(|revision| return revision["id"].as_str().expect("an id").to_string()).collect();
        return (ids, index["active"].as_str().expect("an active revision").to_string());
    }

    /// Whether the checklist of the save to play next has the item done.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn done(&self, category: &str) -> u64
    {
        let checklist = self.json(&["progress", "--json"]);
        let categories = checklist["categories"].as_array().expect("categories");
        let found = categories.iter().find(|entry| return entry["id"] == category).expect("the category");
        return found["done"].as_u64().expect("a count");
    }
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn the_save_of_a_set_is_edited_and_marked_as_revisions_that_can_be_gone_back_to()
{
    let set = PlayedSet::new("edit-save-set");
    let file = set.live.join(PLAYED_SAVE);
    let before = fs::read(&file).expect("read the save");
    let (first, _) = set.revisions();
    assert_eq!(first.len(), 1);
    let listed = set.run(&["saves", "discover", "--save-root", &set.live.display().to_string()]);
    let (folder, own) = listed.split_once("save set main, which the next launch of played").expect("both lists");
    assert!(folder.contains(PLAYED_SAVE) && own.contains(PLAYED_SAVE), "{listed}");
    let [done, undone] = ["tags:tagging_spots_spot00", "tags:tagging_spots_spot01"];
    let tags = set.done("tags");

    set.run(&["saves", "patch", "--set", "player.cash=4321.00"]);
    let (edited, active) = set.revisions();
    assert_eq!((edited.len(), edited.last()), (2, Some(&active)), "the edit is a revision the set goes on from");
    let answer = set.json(&["saves", "undo", "--json"]);
    assert_eq!(answer["taken_back"], "edited: Cash");
    assert_eq!(set.revisions().0.len(), 3, "nothing is lost by it");
    let nothing_left = run_failing_with_env(&set.game, &["saves", "undo"], &set.environment());
    assert!(String::from_utf8_lossy(&nothing_left.stderr).contains("nothing to take back"));
    set.run(&["saves", "patch", "--set", "player.cash=4321.00"]);
    let (edited, _) = set.revisions();

    set.run(&["saves", "mark", "--done", done, "--done", undone]);
    let marked = set.done("tags");
    assert!(marked > 0 && marked >= tags, "{marked} of the tags are done, {tags} were");
    set.run(&["saves", "mark", "--not-done", undone]);
    assert_eq!(set.done("tags"), marked - 1);
    let (_, active) = set.revisions();
    assert!(!edited.contains(&active));

    let refused = run_failing_with_env(&set.game, &["saves", "mark", "--done", "tags:no-such-tag"], &set.environment());
    let refused = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(refused.contains("no-such-tag"), "{refused}");
    assert_eq!(set.revisions().1, active, "a refused mark changes nothing");

    let checklist = set.json(&["progress", "--json"]);
    let fixed = checklist["cannot_mark"].as_array().expect("the items that cannot be marked");
    assert!(fixed.iter().all(|item| return item["category"] != "tags"), "{fixed:?}");

    let start = first.first().expect("the first revision");
    set.run(&["saves", "set", "activate", "main", start]);
    assert_eq!(set.done("tags"), tags, "the first revision still has the save as it was");
    assert_eq!(fs::read(&file).expect("read the save"), before, "the save folder is never written");
    fs::remove_dir_all(&set.root).expect("remove the fixture");
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn the_checklist_is_followed_over_the_saves_of_a_set_and_written_to_files()
{
    let set = PlayedSet::new("progress-of-a-set");
    let found = set.json(&["progress", "--json"]);
    let tags = found["categories"].as_array().expect("categories").iter().find(|entry| return entry["id"] == "tags");
    let open = tags.expect("the tags")["missing_items"][0].clone();
    let item = format!("tags:{}", open["id"].as_str().expect("an id"));
    set.run(&["saves", "mark", "--done", &item]);

    let history = set.json(&["progress", "--history", "--json"]);
    assert_eq!(history["save_set"], "main");
    let saves = history["saves"].as_array().expect("the saves");
    assert_eq!(saves.len(), 2, "{history}");
    assert_eq!((&saves[0]["edited"], &saves[1]["edited"]), (&false.into(), &true.into()));
    assert_eq!(saves[0]["changed"].as_array().map(Vec::len), Some(0));
    assert_eq!(saves[1]["changed"][0]["id"], open["id"]);
    assert_eq!(saves[1]["done"].as_u64(), saves[0]["done"].as_u64().map(|done| return done + 1));
    let told = set.run(&["progress", "--history"]);
    assert!(told.contains(open["name"].as_str().expect("a name")) && told.contains("edited"), "{told}");

    let name = open["name"].as_str().expect("a name");
    for (file, ticked) in [("list.md", "- [x] "), ("list.csv", "done"), ("list.html", " checked>")]
    {
        let path = set.root.join(file);
        set.run(&["progress", "--export", &path.display().to_string()]);
        let written = fs::read_to_string(&path).expect("read the file");
        let line = written.lines().find(|line| return line.contains(name)).expect("the item is listed");
        assert!(line.contains(ticked), "{line}");
    }
    let wrong = set.root.join("list.txt").display().to_string();
    let refused = run_failing_with_env(&set.game, &["progress", "--export", &wrong], &set.environment());
    assert!(String::from_utf8_lossy(&refused.stderr).contains(".md, .csv or .html"));
    assert!(!PathBuf::from(&wrong).exists());
    fs::remove_dir_all(&set.root).expect("remove the fixture");
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn without_a_save_set_the_backups_tell_how_far_the_player_was()
{
    let played = PlayedSet::without_set("progress-of-a-folder");
    let refused = PlayedSet::without_set("progress-without-a-save");
    fs::remove_file(refused.live.join(PLAYED_SAVE)).expect("start without a save");
    let output = run_failing_with_env(&refused.game, &["progress", "--history"], &refused.environment());
    let told = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(told.contains("no save of this game was found in") && told.contains("saves"), "{told}");

    let found = played.json(&["progress", "--json"]);
    let tags = found["categories"].as_array().expect("categories").iter().find(|entry| return entry["id"] == "tags");
    let open = tags.expect("the tags")["missing_items"][0].clone();
    played.run(&["saves", "snapshot"]);
    let live = played.live.join(PLAYED_SAVE).display().to_string();
    played.run(&["saves", "mark", &live, "--done", &format!("tags:{}", open["id"].as_str().expect("an id"))]);

    let history = played.json(&["progress", "--history", "--json"]);
    assert_eq!((&history["backups"], &history["save_set"]), (&2.into(), &serde_json::Value::Null));
    let saves = history["saves"].as_array().expect("the saves");
    assert_eq!(saves.len(), 2, "{history}");
    assert_eq!(saves[1]["changed"][0]["id"], open["id"]);
    assert!(saves[0]["path"].as_str().is_some_and(|path| return path.contains("save-backups")), "{history}");
    assert_eq!((&saves[0]["edited"], &saves[1]["edited"]), (&false.into(), &true.into()));
    let told = played.run(&["progress", "--history"]);
    assert!(told.contains("the save folder and its") && told.contains("edited in the manager"), "{told}");

    let taken_back = played.run(&["saves", "undo"]);
    assert!(taken_back.contains("taken back: ") && taken_back.contains("the edited save is kept"), "{taken_back}");
    assert_eq!(played.json(&["progress", "--json"])["categories"], found["categories"], "the save is as it was");
    for game in [played, refused]
    {
        fs::remove_dir_all(&game.root).expect("remove the fixture");
    }
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn what_the_story_offers_now_is_told_apart_from_what_comes_later()
{
    let set = PlayedSet::new("story-of-a-save");
    let story = set.json(&["progress", "--story", "--json"])["story"].take();
    let parts = story["parts"].as_array().expect("the parts of the story");
    assert!(parts.iter().any(|part| return part["state"] == "current"), "{parts:?}");
    // The sample save is made up: in it a stronghold was won before its mission.
    let early = story["done_too_early"][0]["name"].as_str().expect("what was done early").to_string();
    let items = story["items"].as_object().expect("what is not done yet");
    let first = |state: &str| {
        let found = items.values().find(|item| return item["state"] == state);
        return found.unwrap_or_else(|| panic!("no item is `{state}`"))["name"].as_str().expect("a name").to_string();
    };
    let (open, later) = (first("now"), first("later"));

    let told = set.run(&["progress", "--story"]);
    let part = parts[0]["name"].as_str().expect("a name");
    assert!(told.contains(part) && told.contains("comes later:"), "{told}");
    let (_, named) = told.split_once("done before the story opens them").expect("what was done early is told");
    assert!(named.contains(&early), "{early}: {named}");
    let now = set.run(&["progress", "--now"]);
    let lists = |name: &str| return now.lines().any(|line| return line.contains(name));
    assert!(lists(&open), "{open}: {now}");
    assert!(!lists(&later), "{later}: {now}");

    let checklist = set.json(&["progress", "--json"]);
    assert_eq!(checklist["story"]["parts"], story["parts"], "the checklist carries the same story");
    fs::remove_dir_all(&set.root).expect("remove the fixture");
}

/// What a codec says about a file, without the names of the parts it came through.
#[test]
fn a_damaged_save_that_a_codec_reads_is_told_as_such()
{
    let root = temp_root("damaged-save");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let save = root.join("SGTA50003").display().to_string();
    for bytes in [vec![1; 100], vec![1; 4000]]
    {
        fs::write(&save, bytes).expect("write the save");
        for command in [vec!["progress", &save], vec!["map", &save], vec!["saves", "layout", &save], vec!["saves", "raw", &save]]
        {
            let refused = run_failing_with_env(&root, &command, &env);
            let told = String::from_utf8_lossy(&refused.stderr).into_owned();
            assert!(told.contains("package `gta-v`: this save of GTA V") && told.contains("is damaged"), "{command:?}: {told}");
        }
    }
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// A save that was cut off while it was written, one with nothing in it, and a larger file
/// under the name of a save.
#[test]
fn a_file_that_is_no_whole_save_is_told_as_such()
{
    let root = temp_root("cut-off-save");
    let whole = fs::read(repo_fixture(&["packages", "saints-row-2", "fixtures", "progress_fixture.bbsave"])).expect("read the sample save");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let save = root.join(PLAYED_SAVE).display().to_string();
    let larger = [whole.as_slice(), &[0; 8]].concat();
    let cases = [(whole.get(..1000).expect("a part of the save"), "has 1000 bytes and a whole save has 240,472, so it was cut off"), (&[], "is empty"), (&larger, "it is another file under that name")];
    for (bytes, what_is_wrong) in cases
    {
        fs::write(&save, bytes).expect("write the save");
        for command in [vec!["progress", &save], vec!["saves", "inspect", &save], vec!["saves", "layout", &save], vec!["saves", "raw", &save]]
        {
            let refused = run_failing_with_env(&root, &command, &env);
            let told = String::from_utf8_lossy(&refused.stderr).into_owned();
            assert!(told.contains(&save) && told.contains(what_is_wrong), "{command:?}: {told}");
        }
    }
    fs::remove_dir_all(&root).expect("remove the fixture");
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn skills_are_set_as_tasks_with_a_way_to_train_and_a_time()
{
    let root = temp_root("skills-of-a-save");
    let save = root.join("progress_fixture.b");
    fs::copy(repo_fixture(&["packages", "gta-sa", "fixtures", "progress_fixture.b"]), &save).expect("copy the sample save");
    let (save, packages) = (save.display().to_string(), repo_packages().display().to_string());
    let config = root.join("manager-config.json").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let run = |arguments: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, arguments, &env).stdout).into_owned();

    let read: serde_json::Value = serde_json::from_str(&run(&["progress", &save, "--skills", "--json"])).expect("the command prints JSON");
    let skills = read["skills"].as_array().expect("the skills");
    let named = |key: &serde_json::Value| {
        let found = skills.iter().find(|skill| return format!("{}/{}", skill["category"], skill["item"]).replace('"', "") == *key);
        return found.unwrap_or_else(|| panic!("no skill {key}"));
    };
    let first = named(&read["train_next"][0]);
    assert!(first["goals"].as_array().is_some_and(|goals| return goals.iter().any(|goal| return goal["needed_for"].is_string())), "{first}");
    assert!(first["now"]["seconds"].as_u64().is_some_and(|seconds| return seconds > 0), "{first}");

    let told = run(&["progress", &save, "--skills"]);
    let (what, name) = (first["now"]["what"].as_str().expect("what to do"), first["name"].as_str().expect("a name"));
    assert!(told.contains(&format!("train next 1: {name}")) && told.contains(what), "{told}");
    let refused = run_failing_with_env(&root, &["progress", &save, "--skills", "--now"], &env);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--skills goes with --json alone"));
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// The fields of the groups `saves values --json` prints.
#[allow(clippy::indexing_slicing)]
fn named_fields(read: &serde_json::Value) -> Vec<&serde_json::Value>
{
    let values = read["groups"].as_array().expect("the groups").iter().flat_map(|group| return group["values"].as_array().expect("values"));
    return values.flat_map(|value| return value["fields"].as_array().expect("fields")).collect();
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn what_a_player_looks_for_is_told_by_name_with_the_address_to_change_it()
{
    let root = temp_root("values-by-name");
    let save = root.join("progress_fixture.b");
    fs::copy(repo_fixture(&["packages", "gta-sa", "fixtures", "progress_fixture.b"]), &save).expect("copy the sample save");
    let (save, packages) = (save.display().to_string(), repo_packages().display().to_string());
    let changed = root.join("changed.bbsave").display().to_string();
    let config = root.join("manager-config.json").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let run = |arguments: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, arguments, &env).stdout).into_owned();

    // The reader of this game cannot list this sample, so its layout tells what it can.
    let read: serde_json::Value = serde_json::from_str(&run(&["saves", "values", &save, "--json"])).expect("the command prints JSON");
    let hour = named_fields(&read).into_iter().find(|field| return field["address"] == "header.hour").expect("the hour").clone();
    assert_eq!((hour["value"].as_str(), hour["limits"][1].as_f64()), (Some("0"), Some(23.0)));

    let sample = repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]).display().to_string();
    let read: serde_json::Value = serde_json::from_str(&run(&["saves", "values", &sample, "--json"])).expect("the command prints JSON");
    let first = named_fields(&read).into_iter().next().expect("the first value").clone();
    let address = first["address"].as_str().expect("its address");
    run(&["saves", "patch", &sample, "--set", &format!("{address}=5120.00"), "--output", &changed]);
    let told = run(&["saves", "values", &changed]);
    let line = told.lines().find(|line| return line.ends_with(address)).unwrap_or_else(|| panic!("no cash in {told}"));
    assert!(line.trim_start().starts_with("Cash") && line.contains("$5120.00"), "{line}");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn every_game_tells_where_its_player_is_and_which_save_says_so()
{
    let set = PlayedSet::new("where-in-every-game");
    fs::create_dir_all(set.root.join("not-a-game")).expect("create a folder without a game");
    let folder = set.root.display().to_string();
    let games = set.json(&["progress", "--games", "--roots", &folder, "--json"]);
    let games = games.as_array().expect("the games");
    assert_eq!(games.len(), 1, "{games:?}");
    let save = &games[0]["save"];
    let checklist = set.json(&["progress", "--json"]);
    let place = checklist["save"].as_str().expect("the save that was read");
    assert!(place.contains(PLAYED_SAVE) && place.contains("`main`"), "{place}");
    assert_eq!(save["save"], checklist["save"], "it is the save `progress` reads");
    let done: u64 = checklist["categories"]
        .as_array()
        .expect("categories")
        .iter()
        .map(|category| return category["done"].as_u64().expect("a count"))
        .sum();
    assert_eq!(save["done"].as_u64(), Some(done));
    assert_eq!(save["story"]["parts"], checklist["story"]["parts"]);

    let told = set.run(&["progress", "--games", "--roots", &folder]);
    assert!(told.contains(place) && told.contains("can be done now") && told.contains(", next: "), "{told}");
    assert!(set.run(&["map"]).contains(place), "the map names its save as well");
    fs::remove_dir_all(set.live.parent().expect("the folder of the test")).expect("remove the fixture");
}

/// A save of Saints Row: The Third that has these numbers and is empty otherwise.
fn third_save(numbers: &[(usize, u32)]) -> Vec<u8>
{
    const LENGTH: usize = 108_776;
    const BUFFER: usize = 0x1AA00;
    let mut save = vec![0_u8; LENGTH];
    for (at, number) in numbers
    {
        save.get_mut(*at..at.saturating_add(4)).expect("inside the save").copy_from_slice(&number.to_le_bytes());
    }
    let counted = save.iter().skip(4).copied().chain(std::iter::repeat_n(0, BUFFER.saturating_sub(LENGTH)));
    let checksum = counted.fold(0_u32, |sum, byte| {
        return (0..8).fold(sum ^ u32::from(byte), |sum, _| return if sum & 1 == 1 { (sum >> 1) ^ 0xEDB8_8320 } else { sum >> 1 });
    });
    save.splice(0..4, checksum.to_le_bytes());
    return save;
}

/// A save with a jump in Loren Square and a barnstorming in Henry Steel Mills to do.
fn save_with_two_stunts() -> Vec<u8>
{
    return third_save(&[(0xff18, 0x0003_3A1D), (0xff28, 0x001C_2062)]);
}

#[test]
fn a_stunt_is_marked_with_both_of_its_counters_and_taken_back()
{
    let root = temp_root("stunts");
    let save = root.join("sr3save_01.sr3s_pc");
    fs::write(&save, save_with_two_stunts()).expect("write the save");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let run = |arguments: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, arguments, &env).stdout).trim().to_string();
    let path = |name: &str| return root.join(name).display().to_string();
    let (save, done, undone) = (path("sr3save_01.sr3s_pc"), path("done.sr3s_pc"), path("undone.sr3s_pc"));
    let values = |save: &str| {
        let fields = ["stunt[0].state", "stats.jumps_found", "statistics.stunt_jumps_found", "stunt[1].state", "stats.aerial_stunts_found", "statistics.barnstorms_found"];
        return fields.map(|field| return run(&["saves", "get", save, field]));
    };
    let (jump, barnstorming) = ("stunt-jumps:loren-square-1", "barnstorming:henry-steel-mills-1");
    run(&["saves", "mark", &save, "--done", jump, "--done", barnstorming, "--output", &done]);
    assert_eq!(values(&done), ["2", "1", "1", "2", "1", "1"]);
    run(&["saves", "mark", &done, "--not-done", jump, "--output", &undone]);
    assert_eq!(values(&undone), ["0", "0", "0", "2", "1", "1"]);
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// The fields that the values of a sheet are read from.
fn fields_of_sheet(package: &str) -> Vec<String>
{
    let sheet = fs::read_to_string(repo_fixture(&["packages", package, "save-editor.toml"])).expect("read the sheet");
    let sheet: toml::Table = toml::from_str(&sheet).expect("the sheet parses");
    let list = |table: &toml::Value, key: &str| return table.get(key).and_then(toml::Value::as_array).cloned().unwrap_or_default();
    let groups = sheet.get("group").and_then(toml::Value::as_array).expect("the groups");
    let values = groups.iter().flat_map(|group| return list(group, "value"));
    let fields = values.flat_map(|value| return value.get("field").cloned().into_iter().chain(list(&value, "fields")).collect::<Vec<_>>());
    return fields.filter_map(|field| return field.as_str().filter(|field| return !field.is_empty()).map(str::to_string)).collect();
}

#[test]
fn every_value_of_the_sheet_of_saints_row_the_third_is_in_its_save()
{
    let root = temp_root("whole-sheet");
    let save = root.join("sr3save_01.sr3s_pc");
    fs::write(&save, save_with_two_stunts()).expect("write the save");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let run = |arguments: &[&str]| return String::from_utf8_lossy(&run_with_env(&root, arguments, &env).stdout).trim().to_string();
    let save = save.display().to_string();
    let read: serde_json::Value = serde_json::from_str(&run(&["saves", "values", &save, "--json"])).expect("the command prints JSON");
    let told: Vec<&str> = named_fields(&read).into_iter().filter_map(|field| return field.get("address")?.as_str()).collect();
    let named = fields_of_sheet("saints-row-3-saves");
    let lost: Vec<&String> = named.iter().filter(|field| return !told.contains(&field.as_str())).collect();
    assert!(named.len() >= 100, "{} fields", named.len());
    assert!(lost.is_empty(), "the sheet names what the save does not have: {lost:?}");

    let richer = root.join("richer.sr3s_pc").display().to_string();
    run(&["saves", "patch", &save, "--preset", "money", "--output", &richer]);
    assert_eq!(run(&["saves", "get", &richer, "player.money"]), "6000000.00");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// A mission unlocks once. Played again, "The Belgian Problem" writes only the choice.
#[test]
fn a_choice_of_saints_row_the_third_takes_its_other_side_away()
{
    let root = temp_root("choices");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    // The tower was kept, and what Cyrus gives for Josh is named second.
    let states = |given: u32, choices: u32| {
        let save = root.join("sr3save_01.sr3s_pc");
        let unlocked = [(0x4428, 0x1300_7154), (0x442c, 0x3F55_2214), (0x49a0, given), (0x12030, choices)];
        // "STAG Party" and the number of Josh, neither of them done.
        let numbers = [unlocked.as_slice(), &[(0x37f0, 0x090C_6227), (0x438c, 0x506B_5825)]].concat();
        fs::write(&save, third_save(&numbers)).expect("write the save");
        let read = run_with_env(&root, &["progress", &save.display().to_string(), "--json"], &env).stdout;
        let read: serde_json::Value = serde_json::from_slice(&read).expect("the command prints JSON");
        let state = |item: &str| return read["story"]["items"][item]["state"].as_str().map(str::to_string);
        let tower = read["categories"].as_array().expect("categories").iter().find(|category| return category["id"] == "tower").expect("the tower");
        return (tower["done"].as_u64(), state("homies/josh"));
    };
    let later = Some("later".to_string());
    assert_eq!(states(0b01, 0), (Some(1), later.clone()), "one end of the tower, and Josh is still to come");
    assert_eq!(states(0b01, 0b1000), (Some(2), later), "the mission was played again for the other end");
    assert_eq!(states(0b11, 0), (Some(1), Some("missed".to_string())), "Josh was handed over");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

#[test]
fn a_weapon_of_saints_row_the_third_costs_what_its_other_levels_do_and_the_drone_has_two_upgrades()
{
    let root = temp_root("weapon-levels");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    // The Reaper Drone and the KA-1 Kobra, which is named first and has as many bits as it has levels.
    let told = |kobra: u32, drone: u32| {
        let save = root.join("sr3save_01.sr3s_pc");
        fs::write(&save, third_save(&[(0x4bc8, 0xDCF5_2EE9), (0x4c90, kobra), (0x4bcc, 0x7994_319C), (0x4c94, drone)])).expect("write the save");
        return String::from_utf8_lossy(&run_with_env(&root, &["progress", &save.display().to_string()], &env).stdout).into_owned();
    };
    let line = |told: &str, item: &str| return told.lines().find(|line| return line.contains(item)).map(str::to_string);
    let first = told(1, 1);
    assert!(line(&first, "missing pistol-police").is_some_and(|line| return line.contains("Costs: $30,000,")), "{first}");
    assert!(line(&first, "missing special-drone").is_some_and(|line| return line.contains("Costs: $120,000,")), "{first}");
    assert!(line(&first, "missing rifle-gang").is_some_and(|line| return line.contains("Costs: $70,000,")), "none of its levels: {first}");
    let last = told(3, 3);
    assert!(line(&last, "missing pistol-police").is_some_and(|line| return line.contains("Costs: $20,000,")), "{last}");
    assert_eq!(line(&last, "missing special-drone"), None, "{last}");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

#[test]
fn a_new_game_of_saints_row_the_third_is_not_told_to_do_what_no_mission_has_opened()
{
    let root = temp_root("new-third-game");
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let told = |save: &[u8], more: &[&str]| {
        let path = root.join("sr3save_01.sr3s_pc");
        fs::write(&path, save).expect("write the save");
        let path = path.display().to_string();
        let arguments: Vec<&str> = ["progress", path.as_str()].into_iter().chain(more.iter().copied()).collect();
        return String::from_utf8_lossy(&run_with_env(&root, &arguments, &env).stdout).into_owned();
    };
    // The missions m01, m03, m06, m07, m10 and m02, the survival in Espina, the last chop shop and a stunt jump.
    let missions = [(14_320, 0x0347_ACD6), (14_336, 0x01B3_6D2F), (14_352, 0x01EC_1C78), (14_368, 0x00B2_1BCE), (14_384, 0x027D_3041), (14_400, 0x07E2_E0EC)];
    let new = [missions.as_slice(), &[(0x3098, 0x0503_DC46), (0x2f14, 0x9963_3CAD), (0xff18, 0x0003_3A1D)]].concat();
    let (now, all) = (told(&third_save(&new), &["--now"]), told(&third_save(&new), &[]));
    for (item, after, how) in [
        ("missing espina (Survival", "We're Going to Need Guns", "bikers"),
        ("missing 2-clovis (", "Return to Steelport", "Rim Jobs"),
        ("missing condor (", "Gang Bang", "STAG"),
        ("missing brutes (", "The Belgian Problem", "phone lists it"),
    ]
    {
        assert!(!now.contains(item), "{item} is said to be possible in {now}");
        let line = all.lines().find(|line| return line.contains(item)).unwrap_or_else(|| panic!("no {item} in {all}"));
        assert!(line.contains(after) && line.contains(how), "{line}");
    }
    assert!(now.contains("missing m01 ("), "the first mission can be played: {now}");
    let a_jump = |told: &str| return told.lines().any(|line| return line.trim_start().starts_with("missing loren-square-") && line.contains("Stunt jump"));
    assert!(a_jump(&all) && !a_jump(&now), "the player is not in the city yet: {now}");
    let in_the_city = [new.as_slice(), &[(14_408, 1 << 6)]].concat();
    assert!(a_jump(&told(&third_save(&in_the_city), &["--now"])), "it is reached with the second mission");

    let third_mission_done = [new.as_slice(), &[(14_344, 1 << 6)]].concat();
    let now = told(&third_save(&third_mission_done), &["--now"]);
    assert!(now.contains("missing espina (Survival") && now.contains("missing 1-karl (") && !now.contains("missing condor ("), "{now}");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

/// A copy of the packages in which the one of Saints Row 2 has a preset more.
fn package_with_a_preset(root: &std::path::Path) -> PathBuf
{
    let packages = root.join("packages");
    copy_folder(&repo_packages(), &packages);
    let layout_path = packages.join("saints-row-2").join("save-layout.toml");
    let layout = fs::read_to_string(&layout_path).expect("read the save layout").replace("\r\n", "\n");
    let preset = r#"
[[format.preset]]
id = "well-off"
name = "Well off"
description = "At least $50,000 and every store. The player keeps more cash if he has it."
set = [
    { field = "player.cash", at_least = 50000 },
    { field = "stores.owned[*].*", to = true },
]
"#;
    // A preset belongs to the format above it, and the save's own format comes first.
    let second = layout
        .match_indices("\n[[format]]\n")
        .nth(1)
        .map_or(layout.len(), |(offset, _)| return offset);
    let (save_format, others) = layout.split_at(second);
    fs::write(&layout_path, format!("{save_format}\n{preset}{others}")).expect("write the save layout");
    return packages;
}

fn copy_folder(from: &std::path::Path, to: &std::path::Path)
{
    fs::create_dir_all(to).expect("create the copied folder");
    for entry in fs::read_dir(from).expect("read the folder to copy")
    {
        let entry = entry.expect("read an entry to copy");
        let target = to.join(entry.file_name());
        if entry.path().is_dir()
        {
            copy_folder(&entry.path(), &target);
        }
        else
        {
            fs::copy(entry.path(), &target).expect("copy a package file");
        }
    }
}

#[test]
#[allow(clippy::indexing_slicing)]
fn a_package_preset_is_listed_and_written_with_single_edits_on_top()
{
    let root = temp_root("save-preset");
    let sample = root.join("sample.bbsave");
    fs::copy(repo_fixture(&["packages", "saints-row-2", "fixtures", "sample.bbsave"]), &sample)
        .expect("copy the SR2 save fixture");
    let original = fs::read(&sample).expect("read the save");
    let packages = package_with_a_preset(&root).display().to_string();
    let config = root.join("manager-config.json").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    let sample = sample.display().to_string();

    let listed = run_with_env(&root, &["saves", "preset", "--list", &sample], &env);
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(listed.contains("well-off") && listed.contains("every store"), "{listed}");

    let richer = root.join("richer.bbsave").display().to_string();
    run_with_env(&root, &["saves", "patch", &sample, "--preset", "well-off", "--output", &richer], &env);
    let value_in = |save: &str, field: &str| -> String {
        let got = run_with_env(&root, &["saves", "get", save, field], &env);
        return String::from_utf8_lossy(&got.stdout).trim().to_string();
    };
    assert_eq!(value_in(&richer, "player.cash"), "50000.00");
    assert_eq!(value_in(&richer, "stores.owned[0].ap_gun"), "1");
    let inspected = run_with_env(&root, &["saves", "inspect", &richer, "--json"], &env);
    let inspected: serde_json::Value = serde_json::from_slice(&inspected.stdout).expect("parse the written save");
    assert_eq!(inspected["checksum"]["verified"], true);

    // A single edit counts over the preset, and a preset never takes cash away.
    let richest = root.join("richest.bbsave").display().to_string();
    let edit = ["saves", "patch", &sample, "--preset", "well-off", "--set", "player.cash=70000.00", "--output", &richest];
    run_with_env(&root, &edit, &env);
    assert_eq!(value_in(&richest, "player.cash"), "70000.00");
    let refused = run_failing_with_env(&root, &["saves", "patch", &richest, "--preset", "well-off"], &env);
    assert!(String::from_utf8_lossy(&refused.stderr).contains("holds all of it already"), "{refused:?}");

    let unknown = run_failing_with_env(&root, &["saves", "patch", &sample, "--preset", "invisible"], &env);
    let unknown = String::from_utf8_lossy(&unknown.stderr).into_owned();
    assert!(unknown.contains("invisible") && unknown.contains("well-off"), "{unknown}");
    assert_eq!(fs::read(&sample).expect("read the save again"), original, "the opened save is left alone");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_blank_save_is_told_as_damaged_and_never_edited()
{
    let root = temp_root("blank-save");
    let save = root.join(PLAYED_SAVE);
    let sample = fs::read(repo_fixture(&["packages", "saints-row-2", "fixtures", "progress_fixture.bbsave"])).expect("read the sample");
    fs::write(&save, vec![0_u8; sample.len()]).expect("write zeros");
    let (save, copy) = (save.display().to_string(), root.join("copy.bbsave").display().to_string());
    let (packages, config) = (repo_packages().display().to_string(), root.join("manager-config.json").display().to_string());
    let environment = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str()), ("SA_MOD_MANAGER_CONFIG", config.as_str())];
    for reading in [vec!["progress", &save], vec!["map", &save], vec!["saves", "values", &save]]
    {
        let shown = run_with_env(&root, &reading, &environment);
        let told = String::from_utf8_lossy(&shown.stdout).into_owned();
        assert!(told.contains("does not match its own checksum"), "{reading:?}: {told}");
    }
    for (arguments, expected) in [
        (vec!["saves", "patch", &save, "--set", "player.cash=5"], "does not match its own checksum"),
        (vec!["saves", "copy", &save, &save, "--address", "player", "--output", &copy], "`saves patch`"),
    ]
    {
        let refused = run_failing_with_env(&root, &arguments, &environment);
        let told = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(told.contains(expected), "{arguments:?}: {told}");
        assert!(!told.contains("usage"), "the command was right, the save is not: {told}");
    }
    let mistyped = run_failing_with_env(&root, &["map", &save, "--nonsense"], &environment);
    let told = String::from_utf8_lossy(&mistyped.stderr).into_owned();
    assert!(told.contains("usage error: unexpected argument `--nonsense`") && told.contains("help"), "{told}");
    fs::remove_dir_all(&root).expect("remove the fixture");
}

#[test]
fn no_command_writes_into_a_folder_a_session_plays_in()
{
    let set = PlayedSet::new("edit-while-played");
    let elsewhere = set.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("create a folder that is no game");
    let folder = set.live.display().to_string();
    set.run(&["saves", "session", "begin", "--set", "main", "--save-root", &folder]);
    let save = set.live.join(PLAYED_SAVE);
    let before = fs::read(&save).expect("the played save");
    let live = save.display().to_string();
    let slot = set.live.join("_1080803623019110006212121026104804.bbsave").display().to_string();
    for (root, arguments) in [
        (&set.game, vec!["saves", "patch", &live, "--set", "player.cash=5"]),
        (&set.game, vec!["saves", "mark", &live, "--done", "cds"]),
        (&set.game, vec!["saves", "patch", &live, "--set", "player.cash=5", "--output", &slot]),
        // The folder is played in, whatever game the command is asked about.
        (&elsewhere, vec!["saves", "patch", &live, "--set", "player.cash=5"]),
        (&elsewhere, vec!["saves", "mark", &live, "--done", "cds"]),
    ]
    {
        let refused = run_failing_with_env(root, &arguments, &set.environment());
        let told = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(told.contains("a session is running on"), "{arguments:?}: {told}");
    }
    assert_eq!(fs::read(&save).expect("the played save"), before, "the game's file is as it was");
    let copy = elsewhere.join(PLAYED_SAVE).display().to_string();
    set.run(&["saves", "patch", &live, "--set", "player.cash=5", "--output", &copy]);
    set.run(&["saves", "session", "end"]);
    fs::remove_dir_all(&set.root).expect("remove the fixture");
}

/// The game's story asks for "Laundry Day" before "Road Rage", and no edit may go
/// beyond the respect there is.
#[test]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
fn a_risky_change_is_written_only_when_it_is_named_and_a_broken_one_never()
{
    let played = PlayedSet::without_set("risky-changes");
    let file = played.live.join(PLAYED_SAVE);
    let before = fs::read(&file).expect("read the save");
    let refused = |arguments: &[&str]| {
        let output = run_failing_with_env(&played.game, arguments, &played.environment());
        assert_eq!(fs::read(&file).expect("read the save"), before, "{arguments:?} wrote something");
        return String::from_utf8_lossy(&output.stderr).into_owned();
    };
    let too_early = "missions:rn03";

    let looked = played.json(&["saves", "mark", "--done", too_early, "--dry-run", "--json"]);
    assert_eq!((&looked["dry_run"], &looked["can_be_written"]), (&true.into(), &true.into()), "{looked}");
    let finding = &looked["findings"][0];
    assert_eq!((&finding["level"], &finding["id"]), (&"risky".into(), &"missions/rn03".into()), "{looked}");
    assert!(finding["why"][0].as_str().is_some_and(|why| return why.contains("Laundry Day")), "{looked}");
    let told = played.run(&["saves", "mark", "--done", too_early, "--dry-run"]);
    assert!(told.contains("RISKY") && told.contains("[missions/rn03]") && told.contains("nothing is written"), "{told}");
    assert_eq!(fs::read(&file).expect("read the save"), before, "a dry run writes nothing");

    let refusal = refused(&["saves", "mark", "--done", too_early]);
    assert!(refusal.contains("--accept-risk missions/rn03"), "it says how to name it: {refusal}");
    let _ = refused(&["saves", "mark", "--done", too_early, "--accept-risk", "missions:rn04"]);

    let chain = played.json(&["saves", "mark", "--done", "missions:rn02", "--done", too_early, "--dry-run", "--json"]);
    let risky = chain["findings"].as_array().expect("findings").iter().filter(|finding| return finding["level"] == "risky").count();
    assert_eq!(risky, 0, "the whole chain is no risk: {chain}");

    let beyond = "player.respect_earned=999999999";
    let looked = played.json(&["saves", "patch", "--set", beyond, "--set", "player.cash=4321.00", "--dry-run", "--json"]);
    assert_eq!(looked["can_be_written"], false, "{looked}");
    assert_eq!(looked["findings"][0]["level"], "stops", "{looked}");
    let refusal = refused(&["saves", "patch", "--set", beyond, "--accept-risk", "player.respect_earned"]);
    assert!(refusal.contains("player.respect_earned"), "{refusal}");

    let written = played.json(&["saves", "mark", "--done", too_early, "--accept-risk", too_early, "--json"]);
    assert_ne!(fs::read(&file).expect("read the save"), before);
    let backup = written["backup"].as_str().expect("a backup is kept");
    assert_eq!(fs::read(backup).expect("read the backup"), before);
    played.run(&["saves", "undo"]);
    assert_eq!(fs::read(&file).expect("read the save"), before);
    fs::remove_dir_all(&played.root).expect("remove the fixture");
}
