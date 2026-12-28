use super::*;
use crate::texture_dictionary::tests::dictionary;
use std::path::PathBuf;

/// A block that is blue all over.
const BLUE: [u8; 8] = [0x1f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

#[test]
fn the_marks_are_the_textures_of_the_radar_by_their_names_in_lower_case()
{
    let file = dictionary(&[("fist", [4, 4], *b"DXT1", &BLUE), ("radar_SHOP", [4, 4], *b"DXT1", &BLUE), ("radardisc", [4, 4], *b"DXT1", &BLUE)]);
    let names = |wanted: Option<&[String]>| {
        let icons = map_icons(&file, wanted).expect("the file is read");
        return icons.into_iter().map(|icon| return icon.name).collect::<Vec<_>>();
    };
    assert_eq!(names(None), ["radar_shop"]);
    assert_eq!(names(Some(&["radar_shop".to_string(), "fist".to_string(), "radar_gone".to_string()])), ["fist", "radar_shop"]);
    let shop = map_icons(&file, None).expect("the file is read").remove(0);
    assert_eq!(shop.picture, MapImage { width: 4, height: 4, rgba: [0, 0, 255, 255].repeat(16) });
}

#[test]
fn a_file_without_marks_says_so()
{
    let error = map_icons(b"nothing", None).expect_err("refused").to_string();
    assert!(error.contains(ICON_FILE), "{error}");
    let error = map_icons(&dictionary(&[("fist", [4, 4], *b"DXT1", &BLUE)]), None).expect_err("refused").to_string();
    assert!(error.contains("radar_"), "{error}");
}

/// Runs only where `SA_MOD_MANAGER_REAL_GTA_SA_ROOT` names an install, which is
/// only read. With `SA_MOD_MANAGER_ICONS_TO` the marks are written into that
/// folder, to look at them.
#[test]
fn a_real_install_gives_all_its_marks()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_SA_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-sa map icons: skipped (SA_MOD_MANAGER_REAL_GTA_SA_ROOT is not set)");
        return;
    };
    let icons = map_icons(&std::fs::read(root.join(ICON_FILE)).expect("the file is there"), None).expect("the marks are read");
    eprintln!("map icons: {}", icons.len());
    assert!(icons.len() >= 60 && icons.iter().any(|icon| return icon.name == "radar_centre"));
    if let Some(folder) = std::env::var_os("SA_MOD_MANAGER_ICONS_TO").map(PathBuf::from)
    {
        for MapIcon { name, picture } in &icons
        {
            let head = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", picture.width, picture.height);
            std::fs::write(folder.join(format!("{name}.pam")), [head.as_bytes(), &picture.rgba].concat()).expect("written");
        }
    }
}
