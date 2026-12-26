//! Tests that a running manager sees an edit inside a package: the process-wide
//! lookups that read package data answer from the edited files.

use super::*;
use std::process::Command;
use std::time::{Duration, Instant};

const THIS_TEST: &str =
    "game::tests::package_edits::every_package_lookup_follows_an_edit_inside_a_package";
const CHILD_MARKER: &str = "SA_MOD_MANAGER_TEST_PACKAGE_EDITS";
const PACKAGE_ROOTS: &str = "SA_MOD_MANAGER_PACKAGE_ROOTS";
/// Longer than the snapshot's recheck interval on a busy machine.
const EDIT_SEEN_WITHIN: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);

/// The words that differ between the two versions of the fixture packages.
fn write_packages(root: &Path, word: &str)
{
    let game = root.join("packages").join("seventh-game");
    fs::create_dir_all(&game).expect("create game package");
    fs::write(
        game.join("package.toml"),
        "id = \"seventh-game\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"the-seventh-game\"\ncompiled_adapter = true\ncapabilities = [\"discovery\", \"variants\", \"compatibility\"]\ndepends = []\n",
    )
    .expect("write game manifest");
    fs::write(
        game.join("discovery.toml"),
        format!("[discovery]\nexecutables = [\"{word}.exe\"]\nloaders = [\"{word}.dll\"]\n"),
    )
    .expect("write discovery spec");
    fs::write(
        game.join("variants.toml"),
        format!("[[variant]]\nid = \"{word}\"\ndisplay_name = \"{word}\"\nexecutables = [\"{word}.exe\"]\n"),
    )
    .expect("write variants spec");
    fs::write(
        game.join("compatibility.toml"),
        format!(
            "[content]\nmergeable_files = [\"{word}.dat\"]\nmergeable_suffixes = [\".{word}\"]\noverride_only_loader_data = [\"{word}-cycle.dat\"]\n"
        ),
    )
    .expect("write compatibility spec");

    let shared = root.join("packages").join("shared-readme");
    fs::create_dir_all(&shared).expect("create shared package");
    fs::write(
        shared.join("package.toml"),
        "id = \"shared-readme\"\nversion = \"0.1.0\"\ncontract = \"1.0-draft\"\nadapter = \"shared-readme\"\ncapabilities = [\"readme\"]\ndepends = []\n",
    )
    .expect("write shared manifest");
    fs::write(
        shared.join("readme.toml"),
        format!(
            "[loader]\nnames = []\n\n[[runtime_step]]\nlabel = \"{word} runtime\"\nnames = [\"{word} runtime\"]\nfiles = [\"{word}.dll\"]\n\n[[source_hint]]\ntarget = \"{word}_scripts\"\nextensions = [\"{word}\"]\nnames = [\"{word}_scripts\"]\n"
        ),
    )
    .expect("write shared readme spec");
}

/// Every process-wide package lookup answers from the `word` version.
fn assert_answers_from(root: &Path, word: &str, other: &str)
{
    use crate::constants::{
        all_game_executable_names, is_game_executable_name, is_loader_proxy_file_name,
        is_package_mergeable_resource_file, is_package_override_only_loader_data,
    };
    assert_eq!(all_game_executable_names(), [format!("{word}.exe")]);
    for (name, expected) in [(word, true), (other, false)]
    {
        assert_eq!(is_game_executable_name(&format!("{name}.EXE")), expected, "{name} executable");
        assert_eq!(is_loader_proxy_file_name(&format!("{name}.dll")), expected, "{name} loader");
        assert_eq!(
            is_package_mergeable_resource_file(&format!("{name}.dat")),
            expected,
            "{name} mergeable file"
        );
        assert_eq!(
            is_package_mergeable_resource_file(&format!("any.{name}")),
            expected,
            "{name} mergeable suffix"
        );
        assert_eq!(
            is_package_override_only_loader_data(&format!("{name}-cycle.dat")),
            expected,
            "{name} override-only data"
        );
    }

    let no_game = GameContext::resolve(&root.join("no-game"));
    let labels: Vec<&str> = no_game
        .readme_runtime_steps()
        .iter()
        .map(|step| step.label.as_str())
        .collect();
    assert_eq!(labels, [format!("{word} runtime")]);
    let targets: Vec<&str> = no_game
        .readme_source_hints()
        .iter()
        .map(|hint| hint.target.as_str())
        .collect();
    assert_eq!(targets, [format!("{word}_scripts")]);

    let install = discover_install_at(&root.join("game")).expect("the install is discovered");
    assert_eq!(install.variants.first().expect("the install has a variant").id, word);
}

/// Runs in a process of its own, because the package roots and the snapshot
/// belong to the whole process.
#[test]
fn every_package_lookup_follows_an_edit_inside_a_package()
{
    if env::var_os(CHILD_MARKER).is_none()
    {
        let root = crate::test_support::test_fixture_root("package-edits");
        fs::create_dir_all(root.join("no-game")).expect("create a folder no game claims");
        fs::create_dir_all(root.join("game")).expect("create game root");
        fs::write(root.join("game").join("first.exe"), b"exe").expect("write first executable");
        fs::write(root.join("game").join("second.exe"), b"exe").expect("write second executable");
        write_packages(&root, "first");
        let output = Command::new(env::current_exe().expect("the test binary"))
            .args([THIS_TEST, "--exact", "--nocapture"])
            .env(CHILD_MARKER, &root)
            .env(PACKAGE_ROOTS, root.join("packages"))
            .env("APPDATA", root.join("appdata"))
            .output()
            .expect("run the test in its own process");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && text.contains("1 passed"),
            "{text}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::remove_dir_all(&root).expect("remove fixture");
        return;
    }
    let root = PathBuf::from(env::var_os(CHILD_MARKER).expect("the fixture root"));
    assert_answers_from(&root, "first", "second");

    write_packages(&root, "second");
    let edited = Instant::now();
    while crate::constants::all_game_executable_names() != ["second.exe"]
    {
        assert!(edited.elapsed() < EDIT_SEEN_WITHIN, "the edit was not seen");
        std::thread::sleep(POLL);
    }
    assert_answers_from(&root, "second", "first");
}
