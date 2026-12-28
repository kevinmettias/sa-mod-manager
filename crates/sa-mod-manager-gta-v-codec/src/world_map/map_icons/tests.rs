//! Marks cut out of a made-up sheet with cells of 4 by 4 pixels, and out of the
//! owner's own archive.

use super::super::resource::SYSTEM_PAGE;
use super::super::tests::{archive_of, filler, noise, put, solid_with_alpha};
use super::*;

const PAGES_AT: usize = 0x80;
const LIST_AT: usize = 0x100;
const RECORDS_AT: usize = 0x140;
const RECORD_BYTES: usize = 0x90;
const NAMES_AT: usize = 0x300;
const FILLER_AT: usize = 0x400;
/// Where the sheet lies in the graphics segment, after another texture.
const SHEET_AT: usize = 0x100;
const BLOCK: usize = 16;
const WHITE_565: u16 = 0xffff;

#[derive(Clone, Copy)]
enum Layout
{
    Enhanced,
    Legacy,
}

/// A dictionary with a border and the sheet, whose cells are empty but for
/// `cells`, each one block.
fn dictionary(layout: Layout, side: usize, cells: &[(usize, usize, Vec<u8>)]) -> Vec<u8>
{
    let mut bytes = vec![0u8; SYSTEM_PAGE];
    let pointer = |segment: u64, at: usize| return ((segment << 28) + u64::try_from(at).expect("offset")).to_le_bytes();
    put(&mut bytes, 0x08, &pointer(5, PAGES_AT));
    put(&mut bytes, PAGES_AT + 8, &[1, 1]);
    put(&mut bytes, 0x30, &pointer(5, LIST_AT));
    put(&mut bytes, 0x38, &2u16.to_le_bytes());
    for (index, (name, side, data_at)) in [("bordertexture", 4, 0), ("Blips_TextureSheet_NG", side, SHEET_AT)].into_iter().enumerate()
    {
        let record = RECORDS_AT + index * RECORD_BYTES;
        let name_at = NAMES_AT + index * 0x40;
        put(&mut bytes, LIST_AT + index * 8, &pointer(5, record));
        put(&mut bytes, record + 0x28, &pointer(5, name_at));
        put(&mut bytes, name_at, name.as_bytes());
        let blocks = (side / 4) * (side / 4);
        let side = u16::try_from(side).expect("side").to_le_bytes();
        match layout
        {
            Layout::Enhanced =>
            {
                // The smaller levels count too.
                put(&mut bytes, record + 0x08, &u32::try_from(blocks + blocks / 4).expect("blocks").to_le_bytes());
                put(&mut bytes, record + 0x0c, &16u32.to_le_bytes());
                put(&mut bytes, record + 0x18, &side);
                put(&mut bytes, record + 0x1a, &side);
                put(&mut bytes, record + 0x1f, &[0x4d]);
                put(&mut bytes, record + 0x22, &[2]);
                put(&mut bytes, record + 0x38, &pointer(6, data_at));
            }
            Layout::Legacy =>
            {
                put(&mut bytes, record + 0x50, &side);
                put(&mut bytes, record + 0x52, &side);
                put(&mut bytes, record + 0x56, &side);
                put(&mut bytes, record + 0x58, b"DXT5");
                put(&mut bytes, record + 0x5d, &[2]);
                put(&mut bytes, record + 0x70, &pointer(6, data_at));
            }
        }
    }
    put(&mut bytes, FILLER_AT, &filler());
    let blocks_along = side / 4;
    let mut graphics = vec![0u8; SHEET_AT + blocks_along * blocks_along * BLOCK];
    for (row, column, block) in cells
    {
        put(&mut graphics, SHEET_AT + (row * blocks_along + column) * BLOCK, block);
    }
    bytes.extend_from_slice(&graphics);
    // The smaller level.
    bytes.extend_from_slice(&noise(0x400, 11));
    return bytes;
}

fn icons(bytes: &[u8], names: Option<&[&str]>) -> Result<Vec<MapIcon>, CodecError>
{
    let names: Option<Vec<String>> = names.map(|names| return names.iter().map(|name| return (*name).to_string()).collect());
    let size = u64::try_from(bytes.len()).expect("size");
    let read = &mut |offset: u64, length: usize| {
        let start = usize::try_from(offset).ok()?;
        return Some(bytes.get(start..start.checked_add(length)?)?.to_vec());
    };
    return read_map_icons(size, read, names.as_deref());
}

fn sheet_with_two_marks(layout: Layout) -> Vec<u8>
{
    let marks = [(1, 8, solid_with_alpha(WHITE_565, 255)), (15, 15, solid_with_alpha(WHITE_565, 51))];
    return archive_of(&[dictionary(layout, 64, &marks)]);
}

#[test]
fn the_marks_of_either_game_are_named_by_their_place()
{
    for layout in [Layout::Enhanced, Layout::Legacy]
    {
        let icons = icons(&sheet_with_two_marks(layout), None).expect("marks");
        let names: Vec<&str> = icons.iter().map(|icon| return icon.name.as_str()).collect();
        assert_eq!(names, ["blips_texturesheet_ng/1_8", "blips_texturesheet_ng/15_15"], "an empty cell is no mark");
        assert_eq!((icons[0].picture.width, icons[0].picture.height), (4, 4));
        assert_eq!(icons[0].picture.rgba, [255; 64]);
        assert_eq!(icons[1].picture.rgba[..4], [255, 255, 255, 51]);
    }
}

#[test]
fn a_colour_paints_what_is_white()
{
    let black = solid_with_alpha(0, 255);
    let bytes = archive_of(&[dictionary(Layout::Enhanced, 64, &[(0, 0, black), (1, 8, solid_with_alpha(WHITE_565, 51))])]);
    let asked = ["blips_texturesheet_ng/1_8#6cb7d6", "blips_texturesheet_ng/0_0#6cb7d6"];
    let icons = icons(&bytes, Some(&asked)).expect("marks");
    assert_eq!(icons[0].name, asked[0]);
    assert_eq!(icons[0].picture.rgba[..4], [0x6c, 0xb7, 0xd6, 51], "the opacity stays");
    assert_eq!(icons[1].picture.rgba[..4], [0, 0, 0, 255], "the edge stays black");
}

#[test]
fn a_name_that_stands_for_no_mark_is_left_out()
{
    let asked = [
        "blips_texturesheet_ng/0_0",
        "blips_texturesheet_ng/1_16",
        "blips_texturesheet_ng/1",
        "blips_texturesheet_ng/1_8#6cb7",
        "blips_texturesheet_ng/1_8#6cb7dg",
        "radar_michael",
    ];
    assert_eq!(icons(&sheet_with_two_marks(Layout::Enhanced), Some(&asked)), Ok(Vec::new()));
}

#[test]
fn a_sheet_that_cannot_be_used_is_named()
{
    let reason = |bytes: &[u8]| return icons(bytes, None).expect_err("refused").to_string();
    assert_eq!(
        reason(&noise(0x4000, 5)),
        "`x64b.rpf` holds no `blips_texturesheet_ng`, the sheet with the marks of the map"
    );
    let uneven = archive_of(&[dictionary(Layout::Enhanced, 72, &[])]);
    assert_eq!(reason(&uneven), "`blips_texturesheet_ng` of 72x72 pixels has no 16x16 marks");
    let mut two_pages = dictionary(Layout::Enhanced, 64, &[]);
    put(&mut two_pages, PAGES_AT + 8, &[2]);
    let reason = reason(&archive_of(&[two_pages]));
    assert!(reason.contains("has a size, place or pixel format"), "{reason}");
}

/// Runs only where `SA_MOD_MANAGER_REAL_GTA_V_ROOT` names an install, which is
/// only read. With `SA_MOD_MANAGER_ICONS_TO` the marks are written into that
/// folder, to look at them.
#[test]
fn the_installed_archive_gives_its_marks()
{
    use std::io::{Read, Seek, SeekFrom};
    use std::path::PathBuf;

    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT").map(PathBuf::from) else
    {
        eprintln!("gta_v map icons: skipped (SA_MOD_MANAGER_REAL_GTA_V_ROOT is not set)");
        return;
    };
    let mut file = std::fs::File::open(root.join(MAP_ARCHIVE)).expect("archive");
    let size = file.metadata().expect("size").len();
    let mut read = |offset: u64, length: usize| {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0u8; length];
        file.read_exact(&mut bytes).ok()?;
        return Some(bytes);
    };
    let mut icons = read_map_icons(size, &mut read, None).expect("marks");
    eprintln!("gta_v map icons: {}", icons.len());
    assert!(icons.len() > 150);
    assert!(icons.iter().all(|icon| return (icon.picture.width, icon.picture.height) == (64, 64)));
    let painted = ["1_8#6cb7d6", "1_14#afedae", "1_9#ffa75f"].map(|place| return format!("{SHEET}/{place}"));
    let painted = read_map_icons(size, &mut read, Some(&painted)).expect("marks");
    assert_eq!(painted.len(), 3, "the three who are played");
    icons.extend(painted);
    if let Some(folder) = std::env::var_os("SA_MOD_MANAGER_ICONS_TO").map(PathBuf::from)
    {
        for MapIcon { name, picture } in &icons
        {
            let head = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", picture.width, picture.height);
            let file = folder.join(format!("{}.pam", name.replace(['/', '#'], "-")));
            std::fs::write(file, [head.as_bytes(), &picture.rgba].concat()).expect("written");
        }
    }
}
