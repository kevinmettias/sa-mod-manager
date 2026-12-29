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

/// Each says which files it is for, and finds what is in a small one.
#[test]
fn the_templates_that_come_with_the_manager_read_files_of_their_format()
{
    let part = |kind: u32, content: &[u8]| {
        let size = u32::try_from(content.len()).expect("small");
        return [&kind.to_le_bytes()[..], &size.to_le_bytes(), &0x1803_FFFF_u32.to_le_bytes(), content].concat();
    };
    let mut archive = [&b"VER2"[..], &1_u32.to_le_bytes(), &1_u32.to_le_bytes(), &2_u16.to_le_bytes(), &0_u16.to_le_bytes(), b"tree.dff"].concat();
    archive.resize(40, 0);
    let model = part(0x10, &[part(0x01, &[1, 0, 0, 0]), part(0x03, &part(0x0253_F2FE, b"trunk"))].concat());
    let program = fs::read(std::env::current_exe().expect("this program")).expect("it can be read");
    for (name, bytes, field, value) in [("img", archive, "name", "tree.dff"), ("renderware", model, "text", "trunk"), ("exe", program, "name", ".text")]
    {
        let fitting = fitting_templates(&bytes);
        let known = fitting.iter().find(|known| return known.name == name).unwrap_or_else(|| panic!("{name} fits: {fitting:?}"));
        let outcome = read_template(&known.path).expect("it is read").run(&bytes, &RunOptions::default());
        assert!(outcome.fault.is_none(), "{name}: {:?}", outcome.fault);
        let found: Vec<_> = outcome.walk().filter(|walked| return walked.field.name == field).map(|walked| return walked.field.shown_value(&bytes)).collect();
        assert!(found.iter().any(|found| return found == value), "{name}: {found:?}");
    }
}
