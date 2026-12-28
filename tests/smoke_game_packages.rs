//! A third-party game package from the user's side: check it, install it, play
//! with it, replace it, remove it and put it back, through the real binary. The
//! application data of every command is a temporary folder.

mod harness;

use harness::{run_failing_with_env, run_with_env, temp_root, write_zip};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

const PACKAGE_ID: &str = "moon-lander";
/// A plugin that accepts whatever the host asks about.
const ACCEPTING_MODULE: &str = r#"(module
    (memory (export "memory") 1)
    (global $next (mut i32) (i32.const 4096))
    (func (export "alloc") (param $len i32) (result i32)
        (local $ptr i32)
        (local.set $ptr (global.get $next))
        (global.set $next (i32.add (local.get $ptr) (local.get $len)))
        (local.get $ptr))
    (data (i32.const 0) "{\"accepted\":true,\"reason\":\"ok\"}")
    (func (export "run") (param i32 i32) (result i64)
        (i64.const 31)))"#;

/// A field of a report, or null when the report has none of that name.
fn field<'v>(value: &'v serde_json::Value, name: &str) -> &'v serde_json::Value
{
    return value.get(name).unwrap_or(&serde_json::Value::Null);
}

/// The files of a package for a game no package of the manager knows.
fn package_files(version: &str) -> BTreeMap<&'static str, Vec<u8>>
{
    let manifest = format!(
        "id = \"{PACKAGE_ID}\"\nversion = \"{version}\"\ncontract = \"1.0-draft\"\nadapter = \"{PACKAGE_ID}\"\ncapabilities = [\"game\", \"discovery\", \"placement\", \"variants\", \"launch\", \"plugins\"]\ndepends = []\n"
    );
    return BTreeMap::from([
        ("package.toml", manifest.into_bytes()),
        ("game.toml", b"[game]\nname = \"Moon Lander\"\n".to_vec()),
        ("discovery.toml", b"[discovery]\nexecutables = [\"MoonLander.exe\"]\n".to_vec()),
        ("placement.toml", b"[destinations]\n\"direct-managed\" = \"mods/{package}\"\n".to_vec()),
        (
            "variants.toml",
            b"[[variant]]\nid = \"classic\"\ndisplay_name = \"Moon Lander\"\nexecutables = [\"MoonLander.exe\"]\n".to_vec(),
        ),
        ("launch.toml", b"[launch]\nstrategy = \"exe\"\ndirect_programs = [\"MoonLander.exe\"]\n".to_vec()),
        (
            "plugins.toml",
            b"[[plugin]]\nid = \"moon-lander.launch\"\nmodule = \"plugins/launch.wasm\"\ncontract = \"1.0\"\noperations = [\"validate_launch\"]\n".to_vec(),
        ),
        ("plugins/launch.wasm", wat::parse_str(ACCEPTING_MODULE).expect("compile the plugin")),
    ]);
}

fn write_folder(folder: &Path, files: &BTreeMap<&'static str, Vec<u8>>)
{
    for (name, content) in files
    {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("create folder");
        fs::write(path, content).expect("write package file");
    }
}

/// Every file under `folder` with its content.
fn tree(folder: &Path) -> BTreeMap<String, Vec<u8>>
{
    let mut files = BTreeMap::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop()
    {
        let Ok(entries) = fs::read_dir(&next) else
        {
            continue;
        };
        for path in entries.map(|entry| return entry.expect("folder entry").path())
        {
            if path.is_dir()
            {
                files.insert(format!("{}/", path.strip_prefix(folder).expect("inside").display()), Vec::new());
                waiting.push(path);
                continue;
            }
            files.insert(
                path.strip_prefix(folder).expect("inside").display().to_string(),
                fs::read(&path).expect("read file"),
            );
        }
    }
    return files;
}

/// A user with a game, an empty application data folder and no package root.
struct User
{
    root: PathBuf,
    game: PathBuf,
}

impl User
{
    fn new(name: &str) -> Self
    {
        let root = temp_root(name);
        let game = root.join("games").join("MoonLander");
        fs::create_dir_all(&game).expect("create game folder");
        fs::create_dir_all(root.join("appdata")).expect("create application data folder");
        fs::create_dir_all(root.join("no-packages")).expect("create empty package root");
        fs::write(game.join("MoonLander.exe"), b"exe").expect("write game executable");
        return Self { root, game };
    }

    fn manager_folder(&self) -> PathBuf
    {
        return self.root.join("appdata").join("sa-mod-manager");
    }

    fn installed(&self) -> PathBuf
    {
        return self.manager_folder().join("packages").join(PACKAGE_ID);
    }

    fn call(&self, arguments: &[&str], package_root: &str, run: fn(&Path, &[&str], &[(&str, &str)]) -> Output) -> Output
    {
        let appdata = self.root.join("appdata").display().to_string();
        let environment = [
            ("APPDATA", appdata.as_str()),
            ("SA_MOD_MANAGER_PACKAGE_ROOTS", package_root),
            ("SA_MOD_MANAGER_CONFIG", ""),
        ];
        return run(&self.root, arguments, &environment);
    }

    /// Run a command that works, and return what it printed.
    fn works(&self, arguments: &[&str]) -> String
    {
        return text_of(&self.call(arguments, "", run_with_env));
    }

    /// Run a command that fails, and return everything it said.
    fn fails(&self, arguments: &[&str]) -> String
    {
        return text_of(&self.call(arguments, "", run_failing_with_env));
    }

    /// The same on a host that has no package at all, not even its own.
    fn fails_without_packages(&self, arguments: &[&str]) -> String
    {
        let empty = self.root.join("no-packages").display().to_string();
        return text_of(&self.call(arguments, &empty, run_failing_with_env));
    }

    fn works_without_packages(&self, arguments: &[&str]) -> String
    {
        let empty = self.root.join("no-packages").display().to_string();
        return text_of(&self.call(arguments, &empty, run_with_env));
    }

    fn json(&self, arguments: &[&str]) -> serde_json::Value
    {
        let output = self.call(arguments, "", run_with_env);
        return serde_json::from_slice(&output.stdout).expect("the command prints JSON");
    }

    /// How serious `doctor` calls the finding `id`, when it reports one. The
    /// made-up game has no save folder, so `doctor` always has a warning.
    fn doctor_severity(&self, game: &str, id: &str) -> Option<String>
    {
        let output = self.call(&["doctor", "--game", game, "--json"], "", run_failing_with_env);
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("doctor prints JSON");
        return field(&report, "findings")
            .as_array()
            .expect("the findings")
            .iter()
            .find(|finding| return field(finding, "id") == id)
            .and_then(|finding| return field(finding, "severity").as_str().map(str::to_string));
    }

    fn game_argument(&self) -> String
    {
        return self.game.display().to_string();
    }

    fn profile(&self) -> PathBuf
    {
        return self.game.join(".sa-mod-manager").join("profiles").join("default.json");
    }

    /// Write the package to a folder that does not have its name.
    fn package_folder(&self, version: &str) -> String
    {
        let folder = self.root.join(format!("download-{version}"));
        write_folder(&folder, &package_files(version));
        return folder.display().to_string();
    }
}

fn text_of(output: &Output) -> String
{
    return format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_new_games_package_is_checked_installed_and_used_without_a_configured_folder()
{
    let user = User::new("package-install-folder");
    let game = user.game_argument();
    let package = user.package_folder("1.0.0");
    let before = user.fails(&["init", "--game", &game]);
    assert!(before.contains("no loaded package recognizes"), "{before}");

    let checked = user.works(&["packages", "validate", &package]);
    assert!(checked.contains("package `moon-lander` 1.0.0") && checked.contains("plugins/launch.wasm"), "{checked}");
    let verdict = user.json(&["packages", "validate", &package, "--json"]);
    assert_eq!(field(&verdict, "accepted"), &true, "{verdict}");
    assert!(!user.manager_folder().join("packages").exists(), "checking a package installs nothing");

    let preview = user.works(&["packages", "install", &package, "--dry-run"]);
    assert!(preview.contains("dry run: nothing was changed"), "{preview}");
    assert!(!user.installed().exists(), "a dry run installs nothing");

    let installed = user.works(&["packages", "install", &package]);
    assert!(installed.contains("installed in"), "{installed}");
    assert_eq!(tree(&user.installed()), tree(Path::new(&package)), "the package is installed as it came");
    let leftovers = tree(&user.manager_folder().join("package-staging"));
    assert_eq!(leftovers, BTreeMap::new(), "nothing stays in the staging folder");

    let listed = user.json(&["packages", "--json"]);
    let entry = listed.as_array().expect("packages").iter().find(|entry| return field(entry, "id") == PACKAGE_ID);
    let entry = entry.expect("the installed package is listed");
    assert_eq!((field(entry, "status"), field(entry, "source")), (&"loaded".into(), &"installed".into()), "{entry}");

    user.works(&["init", "--game", &game]);
    let executable = user.game.join("MoonLander.exe").display().to_string();
    user.works(&["launch-check", "--game", &game, "--executable", &executable]);
    user.works(&["prepare-run", "default", "--game", &game]);
    let preflight = user.works(&["preflight", "default", "--game", &game]);
    assert!(!preflight.contains("no loaded game package"), "{preflight}");
}

#[test]
fn a_package_installs_from_a_zip_with_the_package_at_the_top_or_in_one_folder()
{
    for (name, prefix) in [("top", ""), ("one-folder", "moon-lander-1.0/")]
    {
        let user = User::new(&format!("package-install-zip-{name}"));
        let files = package_files("1.0.0");
        let names: Vec<(String, &[u8])> =
            files.iter().map(|(file, content)| return (format!("{prefix}{file}"), content.as_slice())).collect();
        let entries: Vec<(&str, &[u8])> = names.iter().map(|(file, content)| return (file.as_str(), *content)).collect();
        let zip = user.root.join("moon.zip");
        write_zip(&zip, &entries);
        let zip = zip.display().to_string();
        user.works(&["packages", "validate", &zip]);
        user.works(&["packages", "install", &zip]);
        let expected = user.package_folder("1.0.0");
        assert_eq!(tree(&user.installed()), tree(Path::new(&expected)), "{name}");
        user.works(&["init", "--game", &user.game_argument()]);
    }
}

#[test]
fn a_zip_that_writes_outside_its_folder_or_holds_no_single_package_is_refused()
{
    let user = User::new("package-install-bad-zip");
    let files = package_files("1.0.0");
    let manifest = files.get("package.toml").expect("the manifest").as_slice();
    let cases: [(&str, Vec<(&str, &[u8])>, &str); 3] = [
        ("escape", vec![("package.toml", manifest), ("../../escaped.txt", b"out")], "escaped.txt"),
        ("two", vec![("a/package.toml", manifest), ("b/package.toml", manifest)], "holds 2 packages (a, b)"),
        ("none", vec![("readme.txt", b"hello")], "holds no game package"),
    ];
    for (name, entries, expected) in cases
    {
        let zip = user.root.join(format!("{name}.zip"));
        write_zip(&zip, &entries);
        let refused = user.fails(&["packages", "install", &zip.display().to_string()]);
        assert!(refused.contains(expected), "{name}: {refused}");
        assert!(!user.installed().exists(), "{name} installs nothing");
    }
    let refused = user.fails(&["packages", "install", &user.game.join("MoonLander.exe").display().to_string()]);
    assert!(refused.contains("is not a game package"), "{refused}");
}

#[test]
fn an_installed_package_is_replaced_only_when_asked_and_the_old_one_is_kept()
{
    let user = User::new("package-replace");
    let first = user.package_folder("1.0.0");
    let second = user.package_folder("1.1.0");
    user.works(&["packages", "install", &first]);
    let refused = user.fails(&["packages", "install", &second]);
    assert!(refused.contains("already installed") && refused.contains("--replace"), "{refused}");
    assert_eq!(tree(&user.installed()), tree(Path::new(&first)), "a refused replacement changes nothing");

    let report = user.json(&["packages", "install", &second, "--replace", "--json"]);
    assert_eq!(field(&report, "change"), &"done", "{report}");
    assert_eq!(tree(&user.installed()), tree(Path::new(&second)));
    let kept = field(&report, "replaced_moved_to").as_str().expect("the replaced package is kept");
    assert!(kept.contains("package-trash"), "{kept}");
    assert_eq!(tree(Path::new(kept)), tree(Path::new(&first)));

    // The kept folder is a package like any other.
    user.works(&["packages", "install", kept, "--replace"]);
    assert_eq!(tree(&user.installed()), tree(Path::new(&first)));
}

#[test]
fn a_broken_package_is_refused_with_its_reasons_and_changes_nothing()
{
    let user = User::new("package-broken");
    user.works(&["packages", "install", &user.package_folder("1.0.0")]);
    let before = tree(&user.manager_folder().join("packages"));
    let broken = user.root.join("broken");
    let mut files = package_files("2.0.0");
    files.insert("discovery.toml", b"[discovery]\nexecutables = 5\n".to_vec());
    files.insert("launch.toml", b"[launch\n".to_vec());
    files.insert("plugins/launch.wasm", wat::parse_str("(module)").expect("compile the plugin"));
    write_folder(&broken, &files);
    let broken = broken.display().to_string();
    for arguments in [
        vec!["packages", "validate", &broken],
        vec!["packages", "install", &broken, "--replace"],
        vec!["packages", "install", &broken, "--replace", "--dry-run"],
    ]
    {
        let refused = user.fails(&arguments);
        for expected in ["discovery.toml", "launch.toml", "`run`"]
        {
            assert!(refused.contains(expected), "{arguments:?} does not name `{expected}`: {refused}");
        }
    }
    assert_eq!(tree(&user.manager_folder().join("packages")), before);
    assert!(!user.manager_folder().join("package-trash").exists(), "the working package was never moved");
}

#[test]
fn a_package_that_did_not_load_is_named_by_doctor_preflight_and_games()
{
    let user = User::new("package-problems");
    let game = user.game_argument();
    user.works(&["packages", "install", &user.package_folder("1.0.0")]);
    user.works(&["init", "--game", &game]);
    let games = user.root.join("games").display().to_string();
    user.works(&["games", "--roots", &games, "--register"]);

    // Two packages somebody copied in by hand: one is broken, one is too new.
    let packages = user.manager_folder().join("packages");
    write_folder(&packages.join("half-copied"), &BTreeMap::from([("package.toml", b"id = \"half-copied\"\n".to_vec())]));
    let future = b"id = \"from-the-future\"\nversion = \"1.0.0\"\ncontract = \"9.0\"\nadapter = \"from-the-future\"\ncapabilities = []\n";
    write_folder(&packages.join("from-the-future"), &BTreeMap::from([("package.toml", future.to_vec())]));
    let doctor = user.fails(&["doctor", "--game", &game]);
    let preflight = user.works(&["preflight", "default", "--game", &game]);
    let listing = user.works(&["games", "--roots", &games]);
    for (command, said) in [("doctor", &doctor), ("preflight", &preflight), ("games", &listing)]
    {
        for expected in ["`half-copied` is not loaded", "`contract` must be a string", "`from-the-future` is not loaded", "package contract 9.0"]
        {
            assert!(said.contains(expected), "{command} does not say `{expected}`: {said}");
        }
        assert!(!said.contains("recognizes this folder"), "{command}: the game itself is recognized: {said}");
    }

    // They are no fault of this game, which has its own package.
    let broken = "packages.refused.half-copied";
    assert_eq!(user.doctor_severity(&game, broken).as_deref(), Some("info"));

    // A registered game nothing recognizes any more is a fault, and is named.
    user.works(&["packages", "remove", PACKAGE_ID]);
    assert_eq!(user.doctor_severity(&game, broken).as_deref(), Some("warning"));
    assert_eq!(user.doctor_severity(&game, "packages.unrecognized-folder").as_deref(), Some("warning"));
    let doctor = user.fails(&["doctor", "--game", &game, "--json"]);
    let listing = user.works(&["games", "--roots", &games]);
    for (command, said) in [("doctor", &doctor), ("games", &listing)]
    {
        assert!(
            said.contains("no loaded game package recognizes this folder") && said.contains("packages install"),
            "{command}: {said}"
        );
    }
}

#[test]
fn a_package_for_a_later_manager_works_without_what_that_one_added()
{
    let user = User::new("package-for-later");
    let game = user.game_argument();
    user.works(&["packages", "install", &user.package_folder("1.0.0")]);
    // As if the package were updated, and the manager were not.
    let mut files = package_files("2.0.0");
    let manifest = String::from_utf8(files.remove("package.toml").expect("a manifest")).expect("text");
    files.insert("package.toml", manifest.replace("\"1.0-draft\"", "\"1.999\"").into_bytes());
    let described = b"[game]\nname = \"Moon Lander\"\nof_a_later_manager = \"text\"\n[later_table]\nnumber = 1\n";
    files.insert("game.toml", described.to_vec());
    write_folder(&user.installed(), &files);

    user.works(&["init", "--game", &game]);
    user.works(&["prepare-run", "default", "--game", &game]);
    let preflight = user.works(&["preflight", "default", "--game", &game]);
    // The made-up game has no save folder, which doctor warns about.
    let doctor = user.fails(&["doctor", "--game", &game]);
    for (command, said) in [("preflight", &preflight), ("doctor", &doctor)]
    {
        for expected in ["`moon-lander` is made for a later manager", "contract 1.999", "update the manager"]
        {
            assert!(said.contains(expected), "{command} does not say `{expected}`: {said}");
        }
        assert!(!said.contains("is not loaded"), "{command}: {said}");
    }
    assert_eq!(user.doctor_severity(&game, "packages.later-package.moon-lander").as_deref(), Some("info"));

    // What cannot be left out refuses it, with both versions and the reason.
    write_folder(&user.installed(), &BTreeMap::from([("discovery.toml", b"[discovery]\nexecutables = 7\n".to_vec())]));
    let refused = user.works(&["packages"]);
    assert!(refused.contains("made for package contract 1.999") && refused.contains("executables"), "{refused}");
    let no_save = user.fails(&["saves", "mark", "--game", &game, "--done", "a:b"]);
    assert!(no_save.contains("no loaded game package recognizes this folder"), "{no_save}");
    assert!(no_save.contains("not loaded: `moon-lander`"), "{no_save}");
}

#[test]
fn a_profile_outlives_the_package_of_its_game()
{
    let user = User::new("package-remove-profile");
    let game = user.game_argument();
    let games = user.root.join("games").display().to_string();
    let package = user.package_folder("1.0.0");
    user.works(&["packages", "install", &package]);
    user.works(&["init", "--game", &game]);
    user.works(&["games", "--roots", &games, "--register"]);
    user.works(&["prepare-run", "default", "--game", &game]);
    let profile = fs::read(user.profile()).expect("the profile exists");

    let preview = user.works(&["packages", "remove", PACKAGE_ID, "--dry-run"]);
    assert!(preview.contains("Moon Lander") && preview.contains("loses its game support"), "{preview}");
    assert!(user.installed().exists(), "a dry run removes nothing");
    let report = user.json(&["packages", "remove", PACKAGE_ID, "--json"]);
    assert_eq!(field(&report, "installs_without_support").as_array().map(Vec::len), Some(1), "{report}");
    let trash = field(&report, "moved_to").as_str().expect("the package is kept").to_string();
    assert!(!user.installed().exists());
    assert_eq!(tree(Path::new(&trash)), tree(Path::new(&package)));

    let executable = user.game.join("MoonLander.exe").display().to_string();
    for arguments in [
        vec!["prepare-run", "default", "--launch", "--game", &game],
        vec!["prepare-run", "default", "--game", &game],
        vec!["environment", "launch", "default", "--game", &game],
        vec!["launch-active", "--game", &game, "--dry-run"],
        vec!["launch-active", "--game", &game],
    ]
    {
        let refused = user.fails(&arguments);
        assert!(refused.contains("package"), "{arguments:?} does not name the missing support: {refused}");
        assert!(!refused.contains("panicked"), "{arguments:?}: {refused}");
        assert_eq!(fs::read(user.profile()).expect("the profile stays"), profile, "{arguments:?} changed the profile");
    }
    // Steam's unmodded launch asks this first. The plain game needs no package.
    let warned = user.works(&["launch-check", "--game", &game, "--executable", &executable]);
    assert!(warned.contains("no loaded game package recognizes this folder"), "{warned}");
    user.works(&["profile-show", "default", "--game", &game]);
    assert_eq!(fs::read(user.profile()).expect("the profile stays"), profile);

    user.works(&["packages", "install", &trash]);
    user.works(&["prepare-run", "default", "--game", &game]);
    user.works(&["launch-check", "--game", &game, "--executable", &executable]);
    assert_eq!(fs::read(user.profile()).expect("the profile stays"), profile);
}

#[test]
fn only_installed_packages_can_be_removed_and_the_bundled_one_takes_over_again()
{
    let user = User::new("package-remove-bundled");
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages").join("volition-vpp");
    let refused = user.fails(&["packages", "remove", "volition-vpp"]);
    assert!(refused.contains("came with the manager"), "{refused}");
    let refused = user.fails(&["packages", "remove", "never-heard-of"]);
    assert!(refused.contains("no package `never-heard-of` is installed"), "{refused}");
    let refused = user.fails(&["packages", "remove", "..\\packages"]);
    assert!(refused.contains("is no package id"), "{refused}");

    let installed = user.works(&["packages", "install", &shipped.display().to_string()]);
    assert!(installed.contains("takes the place of the package with this id that came with the manager"), "{installed}");
    let removed = user.works(&["packages", "remove", "volition-vpp"]);
    assert!(removed.contains("came with the manager is used again"), "{removed}");
    assert!(shipped.join("package.toml").is_file(), "the bundled package is untouched");

    // A package from a configured folder belongs to that folder.
    let configured = user.root.join("configured");
    write_folder(&configured.join(PACKAGE_ID), &package_files("1.0.0"));
    let refused = user.call(&["packages", "remove", PACKAGE_ID], &configured.display().to_string(), run_failing_with_env);
    let refused = text_of(&refused);
    assert!(refused.contains("package_roots") && refused.contains("cannot be removed"), "{refused}");
    assert!(configured.join(PACKAGE_ID).join("package.toml").is_file());
}

#[test]
fn a_host_without_packages_still_answers_about_profiles_order_and_backups()
{
    let user = User::new("package-none-loaded");
    let game = user.game_argument();
    user.works(&["packages", "install", &user.package_folder("1.0.0")]);
    user.works(&["init", "--game", &game]);
    user.works(&["packages", "remove", PACKAGE_ID]);
    let profile = fs::read(user.profile()).expect("the profile exists");
    let state = user.game.join(".sa-mod-manager");

    for arguments in [
        vec!["profiles", &game],
        vec!["profile-show", "default", "--game", &game],
        vec!["profile-copy", "default", "second", "--game", &game],
        vec!["profile-diff", "default", "second", "--game", &game],
        vec!["load-order", "default", "--game", &game],
        vec!["backup", "create", "--game", &game],
        vec!["backup", "list", "--game", &game],
        vec!["mod", "list", "--game", &game],
        vec!["preflight", "default", "--game", &game],
    ]
    {
        let said = user.works_without_packages(&arguments);
        assert_names_no_other_game(&arguments, &said);
    }
    assert!(state.join("profiles").join("second.json").is_file(), "the copied profile is written");
    for arguments in [
        vec!["prepare-run", "default", "--game", &game],
        vec!["prepare-run", "default", "--launch", "--game", &game],
        vec!["environment", "launch", "default", "--game", &game],
        vec!["launch-active", "--game", &game, "--dry-run"],
        vec!["saves", "snapshot", "--game", &game],
    ]
    {
        let said = user.fails_without_packages(&arguments);
        assert!(said.contains("package"), "{arguments:?} does not say that a package is missing: {said}");
        assert_names_no_other_game(&arguments, &said);
    }
    assert_eq!(fs::read(user.profile()).expect("the profile stays"), profile);
}

fn assert_names_no_other_game(arguments: &[&str], said: &str)
{
    let lower = said.to_lowercase();
    for wrong in ["panicked", "gta", "san andreas", "cleo"]
    {
        assert!(!lower.contains(wrong), "{arguments:?} says `{wrong}`: {said}");
    }
}
