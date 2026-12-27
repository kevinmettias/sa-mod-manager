//! Tests for CLEO runtime detection, the script and plugin inventory, the CLEO diagnostics and the file signature checks.

use super::*;
use super::script_inventory::{
    SAMPLE_SRTTR_FILE, bundled_plugin_status, script_version_label,
    is_script_module, is_pe_image,
};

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
fn cleo_script_version_maps_extension_to_runtime()
{
    let game = temporary_directory("script-version");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
    let layout = super::script_runtime::script_runtime_layout(&game);
    assert_eq!(
        script_version_label(Path::new("a/speedo.cs"), layout.as_ref()),
        Some("CLEO5")
    );
    assert_eq!(
        script_version_label(Path::new("a/legacy.cs4"), layout.as_ref()),
        Some("CLEO4 compat")
    );
    assert_eq!(
        script_version_label(Path::new("a/older.cs3"), layout.as_ref()),
        Some("CLEO3 compat")
    );
    fs::remove_dir_all(&game).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn bundled_plugin_status_marks_installed_and_missing()
{
    let installed = BTreeSet::from(["sa.inifiles".to_string(), "sa.audio".to_string()]);
    let bundled: Vec<String> = ["SA.Audio", "SA.IniFiles", "SA.Text"]
        .iter()
        .map(|name| name.to_string())
        .collect();
    let status = bundled_plugin_status(&installed, &bundled);
    let present: BTreeSet<&str> = status
        .iter()
        .filter(|(_, ok)| *ok)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(present, BTreeSet::from(["SA.Audio", "SA.IniFiles"]));
    // Every bundled plugin is accounted for, present or not.
    assert_eq!(status.len(), bundled.len());
    assert!(status.iter().any(|(name, ok)| *name == "SA.Text" && !ok));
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

#[test]
fn cleo_module_check_reads_header_magic()
{
    let dir = temporary_directory("module");
    let good = dir.join("lib.s");
    fs::write(&good, SAMPLE_SRTTR_FILE).expect("the test fixture is created before this assertion reads it");
    let bad = dir.join("bad.s");
    fs::write(&bad, b"not a module").expect("the test fixture is created before this assertion reads it");
    assert!(is_script_module(&good));
    assert!(!is_script_module(&bad));
    fs::remove_dir_all(&dir).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn portable_executable_image_check_distinguishes_library_from_bytecode()
{
    let dir = temporary_directory("pe");
    let dll = dir.join("plugin.cleo");
    // A PE image starts with the "MZ" DOS header magic.
    fs::write(&dll, b"MZ\x90\x00rest of a dll").expect("the test fixture is created before this assertion reads it");
    let script = dir.join("script.cs");
    // A compiled CLEO script is SCM bytecode, here a goto opcode_bytes 0002.
    fs::write(&script, b"\x02\x00\x01\x00\x00\x00\x00").expect("the test fixture is created before this assertion reads it");
    let empty = dir.join("empty.cleo");
    fs::write(&empty, b"").expect("the test fixture is created before this assertion reads it");

    assert!(is_pe_image(&dll));
    assert!(!is_pe_image(&script));
    assert!(!is_pe_image(&empty));
    assert!(!is_pe_image(&dir.join("missing.cleo")));

    fs::remove_dir_all(&dir).expect("the test fixture is created before this assertion reads it");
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
