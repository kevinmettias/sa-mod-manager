//! Binding profiles to sets and the default environment vault.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn profiles_share_a_set_and_can_bind_another()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("main");
    create_save_set(&root, "alt", None, NewSaveSetSource::Live(&roots)).fixture("alt");
    let profiles = state_directory(&root).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    for name in profiles_share_a_set_and_can_bind_another_cases()
    {
        fs::write(
            profiles.join(format!("{name}.json")),
            format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
        )
        .fixture("write profile");
    }
    set_profile_save_set(&root, "p1", Some("main")).fixture("bind p1");
    set_profile_save_set(&root, "p2", Some("main")).fixture("bind p2");
    let p1 = read_profile_json(&profiles.join("p1.json")).fixture("read p1");
    let p2 = read_profile_json(&profiles.join("p2.json")).fixture("read p2");
    assert_eq!(profile_save_set(&p1).as_deref(), Some("main"));
    assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
    // One profile can switch sets without affecting the other.
    set_profile_save_set(&root, "p1", Some("alt")).fixture("rebind");
    let p1 = read_profile_json(&profiles.join("p1.json")).fixture("read p1");
    let p2 = read_profile_json(&profiles.join("p2.json")).fixture("read p2");
    assert_eq!(profile_save_set(&p1).as_deref(), Some("alt"));
    assert_eq!(profile_save_set(&p2).as_deref(), Some("main"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `profiles_share_a_set_and_can_bind_another`, declared apart from the logic that reads them.
pub(super) fn profiles_share_a_set_and_can_bind_another_cases() -> Vec<&'static str>
{
    return vec!["p1", "p2"];
}

pub(super) fn write_profile(root: &Path, name: &str)
{
    let profiles = state_directory(root).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    fs::write(
        profiles.join(format!("{name}.json")),
        format!(r#"{{"version":1,"name":"{name}","mods":[]}}"#),
    )
    .fixture("profile");
}

#[test]
fn first_environment_launch_inherits_live_once_then_reuses_the_vault()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"pre");
    write_profile(&root, "p");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let (name, created) =
        ensure_environment_vault(&root, "p", &roots).fixture("vault");
    assert_eq!(name, default_vault_name("p"));
    assert!(created);
    let index = read_save_set_index(&root, &name).fixture("index");
    assert_eq!(index.revisions.len(), 1);
    assert_eq!(index.revisions.first().expect("the first revision").file_count, 1);
    let profile = read_profile_json(&state_directory(&root).join("profiles").join("p.json"))
        .fixture("profile");
    assert_eq!(profile_save_set(&profile).as_deref(), Some(name.as_str()));

    // The second launch must not inherit the changed live saves again.
    write_save(&live, "GTASAsf1.b", b"changed");
    write_save(&live, "GTASAsf2.b", b"new");
    let (again, created_again) =
        ensure_environment_vault(&root, "p", &roots).fixture("reuse");
    assert_eq!(again, name);
    assert!(!created_again);
    let index = read_save_set_index(&root, &name).fixture("index");
    assert_eq!(index.revisions.len(), 1);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_machine_state_set_cannot_be_bound_as_a_play_set()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"live");
    write_profile(&root, "p");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let snapshot = root.join("emulator-state");
    fs::create_dir_all(&snapshot).fixture("snapshot");
    fs::write(snapshot.join("state.bin"), b"machine").fixture("state");
    import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &snapshot,
        reason: "emulator state",
        source_label: "emulator",
        label: None,
        tags: &[],
        provider: Some("emulator"),
        format: Some("pcsx2"),
        make_active: true,
    })
    .fixture("import emulator state");
    let error = set_profile_save_set(&root, "p", Some("main"))
        .expect_err("machine state cannot be a play set");
    assert!(
        format!("{error}").contains("does not represent save files"),
        "{error}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_bound_set_wins_over_the_default_vault()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"bound");
    write_profile(&root, "p");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    set_profile_save_set(&root, "p", Some("main")).fixture("bind");
    let (name, created) =
        ensure_environment_vault(&root, "p", &roots).fixture("bound");
    assert_eq!(name, "main");
    assert!(!created);
    assert!(!is_save_set_present(&root, &default_vault_name("p")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
