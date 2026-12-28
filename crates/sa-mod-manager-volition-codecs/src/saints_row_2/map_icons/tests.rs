use super::super::texture_pack::tests::pack;
use super::super::vpp::read_effective_file;
use super::*;
use std::path::PathBuf;

/// The table of one sheet: the name of each picture with its left, its top, its
/// width and its height.
fn table(sheet: &str, pictures: &[(&str, [u8; 4])]) -> String
{
    let pictures: String = pictures
        .iter()
        .map(|(name, [left, top, width, height])| {
            return format!(
                "<Properties>\r\n<Name>{name}</Name>\r\n<StartX>{left}</StartX>\r\n<StartY>{top}</StartY>\r\n\
                 <ImageWidth>{width}</ImageWidth>\r\n<ImageHeight>{height}</ImageHeight>\r\n</Properties>\r\n"
            );
        })
        .collect();
    return format!("<BitmapSheets>\r\n<Name>{sheet}</Name>\r\n<Images>\r\n{pictures}</Images>\r\n</BitmapSheets>\r\n");
}

/// A sheet of 3 by 2 pixels, each with its number as its blue.
fn files(table: String) -> [Vec<u8>; 3]
{
    let sheet: Vec<u8> = (1..=6).flat_map(|blue| return [blue, 0, 0, 255]).collect();
    let (header, pixels) = pack(&[("ui_other", [1, 1], 407, &[0; 4]), ("ui_sheet", [3, 2], 407, &sheet)]);
    return [format!("<root><Table>{table}</Table></root>").into_bytes(), header, pixels];
}

fn blues(icon: &MapIcon) -> Vec<u8>
{
    return icon.picture.rgba.chunks_exact(4).filter_map(|pixel| return pixel.get(2).copied()).collect();
}

#[test]
fn a_mark_is_cut_out_of_its_sheet()
{
    let files = files(table("UI_Sheet", &[("Map_Right", [1, 0, 2, 2]), ("ui_menu", [0, 0, 1, 1]), ("map_last", [2, 1, 1, 1])]));
    let icons = map_icons(&files, None).expect("the marks are read");
    let found: Vec<_> = icons.iter().map(|icon| return (icon.name.as_str(), icon.picture.width, icon.picture.height, blues(icon))).collect();
    assert_eq!(found, [("map_right", 2, 2, vec![2, 3, 5, 6]), ("map_last", 1, 1, vec![6])]);
    let asked = ["map_last", "map_gone", "ui_menu"].map(str::to_string);
    let asked = map_icons(&files, Some(&asked)).expect("the marks are read");
    assert_eq!(asked.iter().map(|icon| return icon.name.as_str()).collect::<Vec<_>>(), ["ui_menu", "map_last"]);
}

#[test]
fn a_mark_outside_of_its_sheet_or_on_no_sheet_is_left_out()
{
    let outside = [("map_wide", [2, 0, 2, 1]), ("map_low", [0, 1, 1, 2]), ("map_flat", [0, 0, 1, 0]), ("map_there", [0, 0, 1, 1])];
    let files = files([table("ui_sheet", &outside), table("ui_gone", &[("map_lost", [0, 0, 1, 1])])].concat());
    let icons = map_icons(&files, None).expect("the marks are read");
    assert_eq!(icons.iter().map(|icon| return icon.name.as_str()).collect::<Vec<_>>(), ["map_there"]);
}

#[test]
fn files_without_marks_say_so()
{
    let error = map_icons(&files(table("ui_sheet", &[("ui_menu", [0, 0, 1, 1])])), None).expect_err("refused").to_string();
    assert!(error.contains("bitmap_sheets.xtbl"), "{error}");
    let [table, _, pixels] = files(String::new());
    let error = map_icons(&[table, Vec::new(), pixels], None).expect_err("refused").to_string();
    assert!(error.contains("interface-backend.peg_pc"), "{error}");
}

/// Runs only where `SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT` names an install,
/// which is only read. With `SA_MOD_MANAGER_ICONS_TO` the marks are written
/// into that folder, to look at them.
#[test]
fn a_real_install_gives_all_its_marks()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT").map(PathBuf::from) else
    {
        eprintln!("saints-row-2 map icons: skipped (SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT is not set)");
        return;
    };
    let files = ICON_FILES.map(|file| return read_effective_file(&root, file).expect("readable game files").expect("game file"));
    let icons = map_icons(&files, None).expect("the marks are read");
    eprintln!("map icons: {}", icons.len());
    assert!(icons.len() >= 140 && icons.iter().any(|icon| return icon.name == "map_other_crib"));
    if let Some(folder) = std::env::var_os("SA_MOD_MANAGER_ICONS_TO").map(PathBuf::from)
    {
        for MapIcon { name, picture } in &icons
        {
            let head = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", picture.width, picture.height);
            std::fs::write(folder.join(format!("{name}.pam")), [head.as_bytes(), &picture.rgba].concat()).expect("written");
        }
    }
}
