use crate::test_support::test_fixture_root;
use sa_mod_manager_byte_templates::RunOptions;
use super::*;

fn folder(name: &str) -> PathBuf
{
    let root = test_fixture_root(name);
    fs::create_dir_all(root.join("shared")).expect("a folder");
    return root;
}

#[test]
fn a_template_finds_what_it_shares_beside_it()
{
    let root = folder("file-templates-shared");
    fs::write(root.join("shared/pair.pat"), "struct Pair { u8 one; u8 two; };").expect("the shared file");
    let path = root.join("pairs.hexpat");
    fs::write(&path, "#include <shared/pair.pat>\nPair pairs[2] @ 0;").expect("the template");
    let outcome = read_template(&path).expect("it is read").run(&vec![1, 2, 3, 4], &RunOptions::default());
    assert!(outcome.fault.is_none(), "{:?}", outcome.fault);
    let last = outcome.walk().last().expect("a field").field;
    assert_eq!((last.name.as_str(), last.at, last.shown_value(&vec![1, 2, 3, 4]).as_str()), ("two", 3, "4"));
}

#[test]
fn a_template_reads_no_file_outside_of_its_folders()
{
    let root = folder("file-templates-outside");
    fs::write(root.join("secret.pat"), "struct Pair { u8 one; };").expect("another file");
    let shared = Shared { folders: vec![root.join("shared")] };
    assert_eq!(shared.text_of("../secret.pat"), None);
    assert_eq!(shared.text_of(&root.join("secret.pat").to_string_lossy()), None);
    assert!(Shared { folders: vec![root] }.text_of("secret.pat").is_some());
}

#[test]
fn a_template_fits_the_files_that_have_its_mark()
{
    let root = folder("file-templates-fits");
    let path = root.join("marked.hexpat");
    fs::write(&path, "#pragma magic [ 47 54 ?? 31 ] @ 0x01\nu8 first @ 0;").expect("the template");
    let template = read_template(&path).expect("it is read");
    assert!(fits(&template, &b"-GTx1".to_vec()));
    assert!(!fits(&template, &b"-GTx2".to_vec()));
    assert!(!fits(&template, &b"-G".to_vec()), "a file that is too short has no mark");
}

#[test]
fn what_is_no_template_is_said_by_its_name()
{
    let root = folder("file-templates-none");
    let path = root.join("notes.txt");
    fs::write(&path, "hello").expect("a file");
    assert!(read_template(&path).err().expect("it is refused").to_string().contains("notes.txt"));
    assert!(find_template("no-such-template").is_err());
}
