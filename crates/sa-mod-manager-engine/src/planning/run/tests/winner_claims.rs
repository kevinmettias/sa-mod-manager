//! Tests that a `winners` rule decides only among the mods that actually provide a destination.

use crate::prelude::FixtureValue;
use super::super::materialize_profile_for_run;
use crate::prelude::*;
use super::*;

#[test]
fn a_winner_rule_never_drops_a_file_its_winner_does_not_provide()
{
    // `modloader/shared/*.dat -> b` decides which copy of a .dat both
    // mods provide. It suppressed every other mod's copy of any matching
    // file, so `only_a.dat`, which `b` does not have, was installed by
    // nobody.
    let game_root = test_root("run_winner_scope");
    let mut entries = Vec::new();
    for (id, load_order, files) in [
        ("a", FIRST_LOAD_ORDER, vec![("x.dat", "from a"), ("only_a.dat", "only a")]),
        ("b", SECOND_LOAD_ORDER, vec![("x.dat", "from b")]),
    ]
    {
        let source = game_root.join("sources").join(id);
        for (name, text) in files
        {
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join(name), text).fixture("write fixture");
        }
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join(id)
            .join("mod.json");
        write_test_mod_config(
            &config,
            id,
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/shared",
            },
        );
        let test_profile_entry_value_2 = test_profile_entry(id, TestModState::Enabled, load_order, &config);
        entries.push(test_profile_entry_value_2);
    }
    // b loads last, so load order alone would also pick b for x.dat; put
    // a last to show the rule, not the order, decides the shared file.
    entries.first_mut().fixture("the first profile entry").load_order = THIRD_LOAD_ORDER;
    let mut extra = BTreeMap::new();
    extra.insert(
        "winners".to_string(),
        serde_json::json!({"modloader/shared/*.dat": "b"}),
    );
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: entries,
        extra,
        ..Default::default()
    };
    write_profile_json_file(
        &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
        &game_root,
        &profile,
    )
    .fixture("write profile");

    materialize_profile_for_run(&game_root, "default").fixture("run");

    let shared = game_root.join("modloader").join("shared");
    assert_eq!(fs::read_to_string(shared.join("x.dat")).fixture("read"), "from b");
    assert_eq!(
        fs::read_to_string(shared.join("only_a.dat")).fixture("a's file its winner lacks is installed"),
        "only a"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

/// How the left-out mod `b` is absent: disabled, or removed entirely.
pub(super) const LEFT_OUT_WINNER_CASES: [(&str, Option<TestModState>); 2] =
    [("disabled", Some(TestModState::Disabled)), ("removed", None)];

#[test]
fn a_winner_rule_naming_a_mod_the_run_leaves_out_decides_nothing()
{
    // The run only knew the files of the mods it deploys, and a claimed
    // winner it did not know counted as providing everything: with `b`
    // disabled or removed, `a`'s copy of x.dat was suppressed and nobody
    // installed it, while preflight said load order would decide.
    for (label, b_state) in LEFT_OUT_WINNER_CASES
    {
        let game_root = test_root(&format!("run_winner_left_out_{label}"));
        let mut entries = Vec::new();
        for (id, load_order, state) in winner_entries(b_state)
        {
            let source = game_root.join("sources").join(id);
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("x.dat"), format!("from {id}"))
                .fixture("write fixture");
            let config = game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json");
            write_test_mod_config(
                &config,
                id,
                &source,
                TestModConfigRoot {
                    source: "payload",
                    target: "modloader/shared",
                },
            );
            if let Some(state) = state
            {
                let test_profile_entry_value = test_profile_entry(id, state, load_order, &config);
                entries.push(test_profile_entry_value);
            }
        }
        let mut extra = BTreeMap::new();
        extra.insert(
            "winners".to_string(),
            serde_json::json!({"modloader/shared/*.dat": "b"}),
        );
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries,
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .fixture("write profile");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|_| panic!("x.dat is installed with b {label}")),
            "from a"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
}

/// How many mods the fixture profiles.
pub(super) const WINNER_ENTRY_COUNT: usize = 2;

/// The two mods' entries, with `b` in the absent state the case names.
pub(super) fn winner_entries(
b_state: Option<TestModState>,
) -> [(&'static str, i32, Option<TestModState>); WINNER_ENTRY_COUNT]
{
return [
    ("a", FIRST_LOAD_ORDER, Some(TestModState::Enabled)),
    ("b", SECOND_LOAD_ORDER, b_state),
];
}

#[test]
fn a_winner_whose_files_are_only_known_once_extracted_still_wins()
{
    // `b` has no library copy: its package is an archive the run extracts
    // as it copies, so its files cannot be listed beforehand. The rule
    // naming it must still decide the file it provides; treating an
    // unlisted winner as providing nothing let `a` (later in load order)
    // overwrite b's copy.
    use std::io::Write;
    let game_root = test_root("run_winner_archive_package");
    let a_source = game_root.join("sources").join("a");
    fs::create_dir_all(a_source.join("payload")).fixture("create fixture");
    fs::write(a_source.join("payload").join("x.dat"), "from a").fixture("write fixture");
    let a_config = game_root.join(".sa-mod-manager").join("mods").join("a").join("mod.json");
    write_test_mod_config(
        &a_config,
        "a",
        &a_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/shared",
        },
    );
    let archive = game_root.join("downloads").join("b.zip");
    fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create fixture");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).fixture("create archive"));
    zip.start_file("payload/x.dat", zip::write::SimpleFileOptions::default())
        .fixture("start entry");
    zip.write_all(b"from b").fixture("write entry");
    zip.finish().fixture("finish archive");
    let b_config = game_root.join(".sa-mod-manager").join("mods").join("b").join("mod.json");
    fs::create_dir_all(b_config.parent().fixture("config dir")).fixture("create fixture");
    fs::write(
        &b_config,
        serde_json::json!({
            "version": 1,
            "id": "b",
            "package": archive,
            "enabled": true,
            "install_roots": [{"source": "payload", "target": "modloader/shared", "kind": "modloader", "enabled": true}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    let mut extra = BTreeMap::new();
    extra.insert("winners".to_string(), serde_json::json!({"modloader/shared/*.dat": "b"}));
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: vec![
            test_profile_entry("b", TestModState::Enabled, FIRST_LOAD_ORDER, &b_config),
            test_profile_entry("a", TestModState::Enabled, SECOND_LOAD_ORDER, &a_config),
        ],
        extra,
        ..Default::default()
    };
    write_profile_json_file(
        &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
        &game_root,
        &profile,
    )
    .fixture("write profile");

    materialize_profile_for_run(&game_root, "default").fixture("run");

    assert_eq!(
        fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
            .fixture("x.dat is installed"),
        "from b"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
