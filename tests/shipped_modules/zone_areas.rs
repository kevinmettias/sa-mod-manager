//! The neighbourhoods of GTA IV as areas of the map, read by the package's
//! shipped WebAssembly module from a made-up zone file and text file.

use crate::install::{Install, shipped_codec};
use sa_mod_manager_plugin_host::NamedArea;

const AREAS: &str = "gta-iv.areas";
const ZONES: &str = "common/data/info.zon";
const TEXTS: &str = "common/text/american.gxt";
/// The game's hash of the label `HARB`.
const HARBOUR: u32 = 0x5564_ACAA;

fn block(tag: &[u8; 4], contents: &[u8]) -> Vec<u8>
{
    let size = u32::try_from(contents.len()).expect("a small block");
    return [tag.as_slice(), &size.to_le_bytes(), contents].concat();
}

/// A text file with one table, `MAIN`, and one text in it.
fn text_file(hash: u32, text: &str) -> Vec<u8>
{
    const FIRST_TABLE: u32 = 24;
    let texts: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    return [
        [4u16, 16].into_iter().flat_map(u16::to_le_bytes).collect(),
        block(b"TABL", &[b"MAIN\0\0\0\0".as_slice(), &FIRST_TABLE.to_le_bytes()].concat()),
        block(b"TKEY", &[0u32.to_le_bytes(), hash.to_le_bytes()].concat()),
        block(b"TDAT", &texts),
    ]
    .concat();
}

#[test]
fn a_neighbourhood_is_its_boxes_with_the_name_of_the_text_file()
{
    let install = Install::new("gta-iv-areas");
    install.write(
        ZONES,
        b"zone\r\nHARB1, 0, 10.0, 20.0, -5.0, 40.0, 60.0, 30.0, 1, HARB\r\n\
          TUNN1, 0, 0.0, 0.0, -50.0, 90.0, 90.0, -20.0, 1, HARB\r\nend\r\n",
    );
    install.write(TEXTS, &text_file(HARBOUR, "The Harbour"));

    let areas = shipped_codec(AREAS).of(&install).areas().expect("read the areas");

    let outline = vec![[10.0, 20.0], [40.0, 20.0], [40.0, 60.0], [10.0, 60.0]];
    assert_eq!(areas, Some(vec![NamedArea { name: "The Harbour".to_string(), region: None, outline }]));
}
