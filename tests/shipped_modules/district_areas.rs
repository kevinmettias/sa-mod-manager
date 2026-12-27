//! The districts of GTA San Andreas as areas of the map, read by the package's
//! shipped WebAssembly module from a made-up zone file and text file.

use crate::install::{Install, shipped_codec};
use sa_mod_manager_plugin_host::NamedArea;

const AREAS: &str = "gta-sa.areas";
const ZONES: &str = "data/info.zon";
const TEXTS: &str = "text/american.gxt";
/// The game's hash of the key `HARBOR`.
const HARBOR: u32 = 0x283B_5A31;

fn section(tag: &[u8; 4], contents: &[u8]) -> Vec<u8>
{
    let size = u32::try_from(contents.len()).expect("a small section");
    return [tag.as_slice(), &size.to_le_bytes(), contents].concat();
}

/// A text file with one table, `MAIN`, and one text in it.
fn text_file(hash: u32, text: &str) -> Vec<u8>
{
    const FIRST_TABLE: u32 = 24;
    return [
        [4u16, 8].into_iter().flat_map(u16::to_le_bytes).collect(),
        section(b"TABL", &[b"MAIN\0\0\0\0".as_slice(), &FIRST_TABLE.to_le_bytes()].concat()),
        section(b"TKEY", &[0u32.to_le_bytes(), hash.to_le_bytes()].concat()),
        section(b"TDAT", &[text.as_bytes(), &[0]].concat()),
    ]
    .concat();
}

#[test]
fn a_district_is_its_box_with_the_name_of_the_text_file()
{
    let install = Install::new("sa-areas");
    let areas = || return shipped_codec(AREAS).of(&install).areas();
    install.write(ZONES, b"zone\r\nHARB1, 0, 10.0, -20.5, -89.0, 30.0, 40.0, 110.0, 1, HARBOR\r\nend\r\n");
    let error = areas().expect_err("no text file").to_string();
    assert!(error.contains("`text/american.gxt`"), "{error}");

    install.write(TEXTS, &text_file(HARBOR, "The Harbour"));

    let outline = vec![[10.0, -20.5], [30.0, -20.5], [30.0, 40.0], [10.0, 40.0]];
    let expected = vec![NamedArea { name: "The Harbour".to_string(), region: None, outline }];
    assert_eq!(areas().expect("read the areas"), Some(expected));
}
