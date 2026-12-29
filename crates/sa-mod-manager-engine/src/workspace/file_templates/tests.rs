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

/// A name in a field of so many bytes.
fn letters(name: &str, room: usize) -> Vec<u8>
{
    let mut bytes = name.as_bytes().to_vec();
    bytes.resize(room, 0);
    return bytes;
}

fn numbers(numbers: &[u32]) -> Vec<u8>
{
    return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
}

/// The template that says it is for these bytes finds a field with this name and this value.
fn finds(name: &str, bytes: &Vec<u8>, field: &str, value: &str)
{
    let fitting = fitting_templates(bytes);
    let known = fitting.iter().find(|known| return known.name == name).unwrap_or_else(|| panic!("{name} fits: {fitting:?}"));
    let outcome = read_template(&known.path).expect("it is read").run(bytes, &RunOptions::default());
    assert!(outcome.fault.is_none(), "{name}: {:?}", outcome.fault);
    let found: Vec<_> = outcome.walk().filter(|walked| return walked.field.name == field).map(|walked| return walked.field.shown_value(bytes)).collect();
    assert!(found.iter().any(|found| return found == value), "{name}: {found:?}");
}

#[test]
fn the_templates_for_texts_read_each_text_at_its_key()
{
    let one = [&[4, 0, 8, 0][..], b"TABL", &numbers(&[12]), &letters("MAIN", 8), &numbers(&[24]), b"TKEY", &numbers(&[16, 6, 7, 0, 8]), b"TDAT", &numbers(&[14]), b"Hello\0", b"Goodbye\0"].concat();
    finds("gxt", &one, "text", "Hello");
    finds("gxt", &one, "text", "Goodbye");
    let wide: Vec<u8> = "Grüße\0".encode_utf16().flat_map(|letter| return letter.to_be_bytes()).collect();
    let other = [numbers(&[0xA84C_7F73]), vec![1, 0, 1, 0], numbers(&[1, 1, 20, 24]), 77_u32.to_be_bytes().to_vec(), wide].concat();
    finds("le_strings", &other, "text", "Grüße");
    finds("le_strings", &other, "checksum", "77");
    // The second table has its name before its keys, and a letter has two bytes.
    let text: Vec<u8> = "Schlüssel\0".encode_utf16().flat_map(|letter| return letter.to_le_bytes()).collect();
    let empty = [&b"TKEY"[..], &numbers(&[0]), b"TDAT", &numbers(&[0])].concat();
    let table = [letters("CAR", 8), b"TKEY".to_vec(), numbers(&[8, 0, 9]), b"TDAT".to_vec(), numbers(&[20]), text].concat();
    let third = [&[4, 0, 16, 0][..], b"TABL", &numbers(&[24]), &letters("MAIN", 8), &numbers(&[36]), &letters("CAR", 8), &numbers(&[52]), &empty, &table].concat();
    finds("gxt-iv", &third, "text", "Schlüssel");
}

#[test]
fn the_template_for_collision_reads_old_and_new_models_and_one_with_wrong_counts()
{
    let bounds = numbers(&[0; 10]);
    let ball = numbers(&[0, 0, 0, 1.5_f32.to_bits(), 0]);
    let old = [numbers(&[1, 1.5_f32.to_bits(), 0, 0, 0, 0]), numbers(&[0, 0, 0, 0])].concat();
    let model = |mark: &[u8], name: &str, shapes: Vec<u8>| {
        let content = [letters(name, 22), vec![9, 0], bounds.clone(), shapes].concat();
        return [mark.to_vec(), numbers(&[u32::try_from(content.len()).expect("small")]), content].concat();
    };
    // The places are counted from the length of the model.
    let new = [&[1, 0, 0, 0, 0, 0, 0, 0][..], &numbers(&[2, 116, 0, 0, 0, 0, 0, 0, 0, 0]), &ball].concat();
    let file = [model(b"COLL", "crate", old), model(b"COLL", "broken", numbers(&[4_000_000])), model(b"COL3", "wall", new)].concat();
    for name in ["crate", "broken", "wall"]
    {
        finds("col", &file, "name", name);
    }
    finds("col", &file, "radius", "1.5");
    finds("col", &file, "balls_at", "116");
}

#[test]
fn the_templates_for_archives_animations_and_textures_read_their_files()
{
    let bone = [letters("Root", 24), numbers(&[3, 1, 0]), vec![1, 0, 2, 0, 3, 0, 4, 0, 5, 0]].concat();
    let animations = [b"ANP3".to_vec(), numbers(&[0]), letters("ped", 24), numbers(&[1]), letters("walk", 24), numbers(&[1, 10, 1]), bone].concat();
    finds("ifp", &animations, "frames", "1, 2, 3, 4, 5");

    let mut archive = [numbers(&[0x5189_0ACE, 4]), vec![0; 0x144], numbers(&[0, 0, 1, 0, 28, 5, 5, 0, u32::MAX])].concat();
    archive.resize(0x800, 0);
    archive.extend(numbers(&[0, 0, 0, 0, 3, u32::MAX, 0]));
    archive.resize(0x1000, 0);
    archive.extend(b"tree\0");
    archive.resize(0x1800, 0);
    archive.extend(b"xtbl\0");
    finds("vpp", &archive, "name", "tree");
    finds("vpp", &archive, "ending", "xtbl");

    let texture = [numbers(&[0]), vec![64, 0, 32, 0, 0x90, 1], vec![0; 38]].concat();
    let list = [b"GEKV".to_vec(), numbers(&[10, 81, 1024]), vec![1, 0, 0, 0, 0, 0, 0, 0], texture, b"tree.tga\0".to_vec()].concat();
    finds("peg", &list, "packing", "DXT1 (400)");
    finds("peg", &list, "name", "tree.tga");

    let texture = [vec![0; 8], vec![0, 1, 128, 0, 0x92, 1], vec![0; 58]].concat();
    let list = [b"GEKV".to_vec(), numbers(&[13, 105, 1024]), vec![1, 0, 0, 0, 0, 0, 0, 0], texture, b"wall.tga\0".to_vec()].concat();
    finds("cvbm", &list, "packing", "DXT5 (402)");
    finds("cvbm", &list, "name", "wall.tga");

    let long = |numbers: &[u64]| return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>();
    let mut archive = [numbers(&[0x5189_0ACE, 6]), vec![0; 0x144], numbers(&[1, 0, 0]), long(&[1, 0, 48, 9, 3, 0])].concat();
    archive.resize(0x1000, 0);
    archive.extend(long(&[0, 0, 0, 3, u64::MAX, 0]));
    archive.resize(0x2000, 0);
    archive.extend(b"map.xtbl\0");
    finds("vpp-6", &archive, "name", "map.xtbl");

    let resource = [b"RSC\x05".to_vec(), numbers(&[8, 0xCDD0_0030]), vec![0x78, 0xDA, 1, 2, 3]].concat();
    finds("resource", &resource, "kind", "Textures (8)");

    let head = [b"DDS ".to_vec(), numbers(&[124, 0x1007, 4, 8, 16, 0, 1]), vec![0; 44], numbers(&[32, 4]), b"DXT5".to_vec(), vec![0; 40]].concat();
    assert_eq!(head.len(), 128);
    finds("dds", &[head, vec![7; 32]].concat(), "packing", "DXT5");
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
        finds(name, &bytes, field, value);
    }
}
