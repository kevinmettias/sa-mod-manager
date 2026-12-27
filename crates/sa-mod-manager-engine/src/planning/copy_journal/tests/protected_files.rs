//! Tests that runtime-layer files, saves and the manager's own state are never copied.

use crate::test_support::remove_fixture_tree;
use super::*;

#[test]
fn runtime_layer_files_are_protected_at_copy_time()
{
    assert!(is_protected_runtime_file(Path::new("bin/dinput8.dll")));
    assert!(is_protected_runtime_file(Path::new("ScriptHookV/vorbisFile.dll")));
    assert!(is_protected_runtime_file(Path::new("GTA5.exe")));
    assert!(!is_protected_runtime_file(Path::new("NativeTrainer.asi")));
    assert!(!is_protected_runtime_file(Path::new("menyooStuff/config.xml")));

    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-guard-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
    assert!(matches!(
        protected_file_kind(Path::new("saves/SGTA400"), &root.join("saves").join("SGTA400"), &root),
        Ok(Some(ProtectedFileKind::SaveData))
    ));
    let script = protected_file_kind(Path::new("plugins/thing.asi"), &root.join("plugins").join("thing.asi"), &root);
    assert!(matches!(script, Ok(None)));
    fs::remove_dir_all(&root).expect("remove fixture");

    // Both Saints Row 3 save spellings are saves for copy protection.
    let sr3 = env::temp_dir().join(format!(
        "sa-mod-manager-sr3-save-guard-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&sr3).expect("create fixture");
    fs::write(sr3.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
    for name in ["sr3save_00.sr3s_pc", "sr3save_01.sr3s"]
    {
        let path = sr3.join("saves").join(name);
        assert!(
            matches!(
                protected_file_kind(&sr3.join("saves").join(name), &path, &sr3),
                Ok(Some(ProtectedFileKind::SaveData))
            ),
            "{name} is save data"
        );
    }
    fs::remove_dir_all(&sr3).expect("remove fixture");
}

/// Every folder the state-destination fixture writes into.
pub(super) const SAMPLE_WRITE_DIRECTORIES: [&str; 5] = [
    "source/scripts",
    "source/.SA-Mod-Manager/profiles",
    ".sa-mod-manager/backups/tx",
    ".sa-mod-manager/profiles",
    ".sa-mod-manager/journals",
];

#[test]
fn a_mod_never_writes_into_the_managers_own_state()
{
    // The manager keeps its profiles, journals and backups in the game
    // folder's `.sa-mod-manager`. A package zipped from a whole game folder
    // carries one, and a root copied to the game root deployed it over
    // the manager's own: the profile being run was replaced, and a
    // `journals/` copy would overwrite the journal its cleanup needs.
    let game_root = env::temp_dir().join(format!(
        "sa-mod-manager-state-destination-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let source = game_root.join("source");
    let state = game_root.join(".sa-mod-manager");
    let backup_root = state.join("backups").join("tx");
    let journal_path = state.join("journals").join("tx.journal");
    for relative in SAMPLE_WRITE_DIRECTORIES
    {
        fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
    }
    fs::write(source.join("scripts").join("mod.asi"), "asi").fixture("the mod's file");
    fs::write(source.join(".SA-Mod-Manager").join("profiles").join("default.json"), "{}").fixture("a stray state file");
    fs::write(state.join("profiles").join("default.json"), "the user's profile").fixture("the manager's profile");
    fs::write(&journal_path, "version=1\n").fixture("start the journal");
    let mut journal = fs::OpenOptions::new()
        .append(true)
        .open(&journal_path)
        .fixture("open the journal");
    let mut context = CopyJournalContext {
        ledger: &DeploymentLedger::default(),
        game_root: &game_root,
        backup_root: &backup_root,
        journal: &mut journal,
        deployment: DeploymentExecution::for_generated_files(),
    };

    apply_copy_tree_with_journal(&source, &game_root, &mut context).fixture("deploy");
    drop(journal);

    assert_eq!(fs::read_to_string(game_root.join("scripts").join("mod.asi")).fixture("the mod deploys"), "asi");
    assert_eq!(
        fs::read_to_string(state.join("profiles").join("default.json")).fixture("read the manager's profile"),
        "the user's profile",
        "the manager's state is untouched"
    );
    let recorded = fs::read_to_string(&journal_path).fixture("read the journal");
    assert!(recorded.contains("blocked_state="), "the held-back file is recorded: {recorded}");
    remove_fixture_tree(&game_root);
}
