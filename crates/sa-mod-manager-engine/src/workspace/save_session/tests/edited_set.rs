//! Editing a save inside a save set: it becomes a revision of its own, and is
//! refused where it would cross a session or another line of play.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{
    SaveRevisionTarget, SetSave, activate_save_revision, materialize_revision, read_save_set_index, saves_of_revision,
};
use super::super::journal_store::write_session;
use super::*;

/// A set with one save and the profile file the game keeps beside it.
fn set_with_a_save(name: &str) -> (PathBuf, SetSave)
{
    let SessionFixture { root, live } = fixture();
    fs::create_dir_all(live.join("7")).fixture("user folder");
    fs::write(live.join("7").join(name), b"played").fixture("write save");
    fs::write(live.join("7").join("profile.bin"), b"profile").fixture("write the file beside it");
    make_set(&root, &live);
    let save = active_save(&root, name);
    return (root, save);
}

/// The save called `name` in the revision the set goes on from.
fn active_save(root: &Path, name: &str) -> SetSave
{
    let index = read_save_set_index(root, "main").fixture("index");
    let revision = index
        .revisions
        .iter()
        .find(|revision| return index.active.as_deref() == Some(revision.id.as_str()))
        .fixture("active revision");
    let saves = saves_of_revision(root, "main", revision, |file| return Ok(file == name)).fixture("saves");
    return saves.first().fixture("the save").save.clone();
}

fn message(outcome: Result<SetSave, AppError>) -> String
{
    return outcome.err().map(|error| return error.to_string()).fixture("a refusal");
}

#[test]
fn an_edited_save_becomes_the_revision_the_set_goes_on_from()
{
    let (root, save) = set_with_a_save("game.bin");
    let edited = save.replace("game.bin", b"edited save", "cash").fixture("store the edit");

    assert_ne!(edited.revision, save.revision);
    assert_eq!(active_save(&root, "game.bin"), edited);
    assert_eq!(edited.read().fixture("read the edit"), b"edited save");
    assert_eq!(save.read().fixture("read the save before"), b"played", "the revision it was in keeps its content");
    let beside = edited.read_beside("profile.bin").fixture("read beside").fixture("the profile file");
    assert_eq!(beside, b"profile", "the files beside the save come along");

    let index = read_save_set_index(&root, "main").fixture("index");
    let revision = index.revisions.iter().find(|revision| return revision.id == edited.revision).fixture("revision");
    assert_eq!(revision.parent.as_deref(), Some(save.revision.as_str()));
    assert_eq!((revision.source.as_str(), revision.reason.as_str()), ("edited", "cash"));
    let folder = revision.roots.first().fixture("the save folder");
    let total: u64 = folder.files.iter().map(|file| return file.bytes).sum();
    assert_eq!(folder.total_bytes, total);
    assert!(folder.files.iter().all(|file| return file.path != "7/game.bin" || file.bytes == 11));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_next_session_begins_from_the_edited_save_and_going_back_undoes_it()
{
    let (root, save) = set_with_a_save("game.bin");
    save.replace("game.bin", b"edited save", "cash").fixture("store the edit");
    let live = root.join("live");
    let restored = |revision: &str| {
        let into = root.join(format!("played-{revision}"));
        materialize_revision(&root, "main", revision, &[SaveRootSource { label: "saves", path: &into }])
            .fixture("put the saves in place");
        return fs::read(into.join("7").join("game.bin")).fixture("the save the game reads");
    };
    let active = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    assert_eq!(restored(&active), b"edited save");

    let first = SaveRevisionTarget { game_root: &root, set: "main", revision_id: &save.revision };
    activate_save_revision(&first).fixture("go back");
    let active = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    assert_eq!(active, save.revision);
    assert_eq!(restored(&active), b"played");
    assert_eq!(fs::read(live.join("7").join("game.bin")).fixture("live"), b"played", "the save folder is not written");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_set_that_moved_on_or_is_played_is_not_edited()
{
    let (root, save) = set_with_a_save("game.bin");
    let edited = save.replace("game.bin", b"first", "one").fixture("store the edit");
    let revisions = || return read_save_set_index(&root, "main").fixture("index").revisions.len();
    assert_eq!(revisions(), 2);
    let refusal = message(save.replace("game.bin", b"second", "two"));
    assert!(refusal.contains("went on from another revision"), "{refusal}");

    let session = session_record(&root, "being-played", &root.join("live"), "running");
    write_session(&root, &session).fixture("write the session");
    let refusal = message(edited.replace("game.bin", b"third", "three"));
    assert!(refusal.contains("is being played"), "{refusal}");
    assert_eq!(revisions(), 2, "a refused edit leaves no revision");
    assert_eq!(edited.read().fixture("read"), b"first");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_edit_under_a_new_name_replaces_the_save_and_never_another_one()
{
    let (root, save) = set_with_a_save("one.sav");
    let refusal = message(save.replace("PROFILE.bin", b"edited", "rename"));
    assert!(refusal.contains("already has a save"), "{refusal}");
    let refusal = message(save.replace("../../two.sav", b"edited", "rename"));
    assert!(refusal.contains("no name for a save"), "{refusal}");

    let renamed = save.replace("two.sav", b"edited", "rename").fixture("store under the new name");
    assert_eq!(renamed.file, "7/two.sav");
    let index = read_save_set_index(&root, "main").fixture("index");
    let revision = index.revisions.iter().find(|revision| return revision.id == renamed.revision).fixture("revision");
    let names: Vec<&str> =
        revision.roots.iter().flat_map(|root| return &root.files).map(|file| return file.path.as_str()).collect();
    assert!(!names.contains(&"7/one.sav"), "{names:?}");
    assert!(names.contains(&"7/two.sav"), "{names:?}");
    let leftovers = fs::read_dir(state_directory(&root).join("tmp")).map_or(0, |entries| return entries.count());
    assert_eq!(leftovers, 0, "the working folder is removed");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
