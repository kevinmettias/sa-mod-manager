use crate::test_support::test_fixture_root;
use sa_mod_manager_byte_editing::source::ByteSource;
use super::*;

fn file_with(name: &str, bytes: &[u8]) -> PathBuf
{
    let root = test_fixture_root(name);
    fs::create_dir_all(&root).expect("a folder");
    let path = root.join("notes.dat");
    fs::write(&path, bytes).expect("a file");
    return path;
}

#[test]
fn a_change_is_written_and_what_was_there_is_kept()
{
    let path = file_with("byte-files-written", b"grove street");
    let mut file = ByteFile::open(&path).expect("it opens");
    assert!(file.save_fields().is_none(), "no package knows it as a save");
    file.document.overwrite(0, b"G").expect("it is changed");
    let written = file.write("a test").expect("it is written");
    assert_eq!(fs::read(&path).expect("the file"), b"Grove street");
    assert!(!written.backup.is_empty());
    assert!(!file.document.is_changed());

    file.document.overwrite(6, b"S").expect("it is changed");
    file.write("again").expect("the second write starts from the first");
    assert_eq!(fs::read(&path).expect("the file"), b"Grove Street");
    take_back_edit(&path).expect("the last edit is taken back");
    assert_eq!(fs::read(&path).expect("the file"), b"Grove street");
}

#[test]
fn a_file_that_another_program_wrote_is_not_written_over()
{
    let path = file_with("byte-files-elsewhere", b"grove street");
    let mut file = ByteFile::open(&path).expect("it opens");
    file.document.overwrite(0, b"G").expect("it is changed");
    fs::write(&path, b"somebody else was here").expect("another program writes");
    assert!(file.was_changed_elsewhere());
    let why = file.write("a test").expect_err("it is refused").to_string();
    assert!(why.contains("another program"), "{why}");
    assert_eq!(fs::read(&path).expect("the file"), b"somebody else was here");
    let copy = path.with_file_name("copy.dat");
    file.write_copy(&copy).expect("a new file can still have the changes");
    assert_eq!(fs::read(&copy).expect("the copy"), b"Grove street");
    assert!(file.write_copy(&copy).is_err(), "a file that is there is not replaced");
}

#[test]
fn a_large_file_is_changed_where_it_lies_and_keeps_its_length()
{
    let path = file_with("byte-files-large", &[7; 5000]);
    let mut file = ByteFile::open_holding(&path, 100).expect("it opens");
    assert!(matches!(file.document.original(), HeldBytes::File(_)));
    file.document.overwrite(10, &[1, 2, 3]).expect("it is changed");
    file.document.overwrite(4000, &[4]).expect("it is changed");
    file.write("a test").expect("it is written");
    let now = fs::read(&path).expect("the file");
    assert_eq!((now.len(), now.get(9..14), now.get(4000)), (5000, Some(&[7, 1, 2, 3, 7][..]), Some(&4)));
    assert_eq!(file.document.bytes(10, 3), Some(vec![1, 2, 3]));

    take_back_edit(&path).expect("it is taken back");
    assert_eq!(fs::read(&path).expect("the file"), vec![7; 5000]);
    assert!(take_back_edit(&path).is_err(), "it is taken back once");
}

#[test]
fn a_large_file_is_not_made_longer_where_it_lies()
{
    let path = file_with("byte-files-longer", &[7; 5000]);
    let mut file = ByteFile::open_holding(&path, 100).expect("it opens");
    file.document.insert(10, &[1]).expect("a byte is put in between");
    let why = file.write("a test").expect_err("it is refused").to_string();
    assert!(why.contains("new file"), "{why}");
    assert_eq!(fs::read(&path).expect("the file"), vec![7; 5000]);
}
