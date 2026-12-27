//! Tests for CLEO runtime detection, the script and plugin inventory, the CLEO diagnostics and the file signature checks.

use super::*;

#[test]
fn cleo_runtime_detects_version_from_layout()
{
    let none = temporary_directory("runtime-none");
    fs::write(none.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    assert_eq!(detect_script_runtime(&none), ScriptRuntimeState::Absent);

    let four = temporary_directory("runtime-4");
    fs::write(four.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(four.join("CLEO").join("cleo_modules")).expect("the test fixture is created before this assertion reads it");
    assert_eq!(detect_script_runtime(&four).id(), "cleo4");

    let five = temporary_directory("runtime-5");
    fs::write(five.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(five.join("CLEO")).expect("the test fixture is created before this assertion reads it");
    fs::write(five.join("CLEO").join(".cleo_config.ini"), "").expect("the test fixture is created before this assertion reads it");
    assert_eq!(detect_script_runtime(&five).id(), "cleo5");

    fs::remove_dir_all(&none).expect("the test fixture is created before this assertion reads it");
    fs::remove_dir_all(&four).expect("the test fixture is created before this assertion reads it");
    fs::remove_dir_all(&five).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_left_over_cleo_plugins_folder_does_not_make_cleo_4_look_like_cleo_5()
{
    // Every `.cleo` used to go into CLEO/cleo_plugins, CLEO 5's folder,
    // CLEO 4's own plugins included. On a CLEO 4 game that folder alone
    // then read as CLEO 5, so later plugins kept going where CLEO 4 never
    // loads them. CLEO 5 ships its bundled `SA.*.cleo` plugins there.
    let game = temporary_directory("runtime-left-over-plugins");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    fs::write(game.join("CLEO.asi"), b"cleo4").expect("the test fixture is created before this assertion reads it");
    let plugins = game.join("CLEO").join("cleo_plugins");
    fs::create_dir_all(&plugins).expect("the test fixture is created before this assertion reads it");
    fs::write(plugins.join("IniFiles.cleo"), b"plugin").expect("the test fixture is created before this assertion reads it");

    assert_ne!(detect_script_runtime(&game).id(), "cleo5");
    let layout = script_runtime_layout(&game).fixture("the game declares a script runtime");
    assert_eq!(installed_plugin_folder(&layout), Some(game.join("CLEO")), "plugins go where CLEO 4 loads them");

    fs::write(plugins.join("SA.Math.cleo"), b"plugin").expect("the test fixture is created before this assertion reads it");
    assert_eq!(detect_script_runtime(&game).id(), "cleo5");
    fs::remove_dir_all(&game).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn script_diagnostics_find_blacklist_and_text_key_conflicts()
{
    let base = temporary_directory("diag");
    let game = base.join("game");
    let cleo = game.join("CLEO");
    fs::create_dir_all(&game).expect("the test fixture is created before this assertion reads it");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(cleo.join("cleo_plugins")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(cleo.join("cleo_text")).expect("the test fixture is created before this assertion reads it");
    fs::write(cleo.join(".cleo_config.ini"), "").expect("the test fixture is created before this assertion reads it"); // marks CLEO5
    // A blacklisted legacy plugin, and two .fxt defining the same key.
    fs::write(cleo.join("cleo_plugins").join("IniFiles.cleo"), b"MZ..").expect("the test fixture is created before this assertion reads it");
    fs::write(cleo.join("cleo_text").join("left.fxt"), "HELLO hi\nONLY_A x\n").expect("the test fixture is created before this assertion reads it");
    fs::write(cleo.join("cleo_text").join("right.fxt"), "HELLO bye\n").expect("the test fixture is created before this assertion reads it");

    let diag = collect_script_diagnostics(&game);
    assert_eq!(diag.blacklisted_plugins, vec!["IniFiles.cleo"]);
    let [conflict] = diag.fxt_conflicts.as_slice() else {
        panic!("only HELLO is shared, got {} conflicts", diag.fxt_conflicts.len());
    };
    assert_eq!(conflict.key, "HELLO");
    assert_eq!(conflict.files, vec!["left.fxt", "right.fxt"]);
    assert!(!diag.is_empty());
    fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
}

fn temporary_directory(tag: &str) -> PathBuf
{
    let dir = env::temp_dir().join(format!(
        "sa-mod-manager-cleo-{tag}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&dir).expect("the test fixture is created before this assertion reads it");
    return dir;
}

#[test]
fn an_unsupported_build_is_told_in_the_words_of_the_runtime()
{
    let game = crate::test_support::MadeUpGame::with_script_host("inspect-script-host", "lua-two");
    let context = crate::game::GameContext::resolve(game.root());
    let runtimes = &context.infrastructure_spec().fixture("the package declares runtimes").runtimes;

    let notes: Vec<String> =
        runtimes.iter().filter_map(super::infrastructure_checklist::unsupported_version_note).collect();

    assert_eq!(notes.len(), 1);
    assert!(notes.iter().all(|note| return note.contains("Lua host needs 1.2 or later") && !note.contains("CLEO")), "{notes:?}");
    assert_eq!(detect_script_runtime(game.root()).to_string(), "Lua 2");
}
