use super::*;
use crate::test_support::{remove_fixture_tree, test_fixture_root};
use std::cell::RefCell;

const WANTED: &str = "own/map.toml";

/// The game is the first word of the folder's name.
fn game_of(folder: &Path) -> Option<String>
{
    let name = folder.file_name()?.to_string_lossy().into_owned();
    return name.split('-').next().filter(|game| return *game != "unknown").map(str::to_string);
}

#[test]
fn only_other_folders_with_the_file_and_the_same_game_are_found()
{
    let root = test_fixture_root("other-installs");
    let folder = |name: &str, has_file: bool| {
        let folder = root.join(name);
        fs::create_dir_all(folder.join("own")).expect("create a game folder");
        if has_file
        {
            fs::write(folder.join(WANTED), "").expect("write the file");
        }
        return folder;
    };
    let (open, twin, bare, other) = (folder("five-old", true), folder("five-new", true), folder("five-bare", false), folder("four", true));
    let unknown = folder("unknown-folder", true);
    let asked = RefCell::new(Vec::new());
    let ask = |folder: &Path| {
        asked.borrow_mut().push(folder.to_path_buf());
        return game_of(folder);
    };
    let folders = || return vec![open.clone(), twin.clone(), root.join("own/../five-new"), bare.clone(), other.clone(), unknown.clone()];
    assert_eq!(with_the_same_game(&open, Path::new(WANTED), folders(), ask), std::slice::from_ref(&twin));
    assert!(!asked.borrow().contains(&bare), "a folder without the file is not asked for its game");
    assert!(with_the_same_game(&other, Path::new(WANTED), folders(), game_of).is_empty(), "no other folder has that game");
    assert!(with_the_same_game(&unknown, Path::new(WANTED), folders(), game_of).is_empty(), "nothing to compare with");
    remove_fixture_tree(&root);
}
