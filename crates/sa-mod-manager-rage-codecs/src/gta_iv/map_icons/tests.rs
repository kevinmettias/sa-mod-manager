use super::*;
use crate::HostFileSource;
use crate::test_files::{MemoryFiles, TestTexture, dictionary};
use std::path::PathBuf;

const RED: [u8; 3] = [200, 10, 20];
const BLUE: [u8; 3] = [10, 20, 200];

fn names(icons: &[MapIcon]) -> Vec<&str>
{
    return icons.iter().map(|icon| return icon.name.as_str()).collect();
}

fn install() -> MemoryFiles
{
    let own = |shade| return dictionary(&[TestTexture::solid("radar_Shop", 4, shade), TestTexture::solid("episode_blip_1", 8, shade)]);
    return MemoryFiles::default()
        .with("pc/textures/blips.wtd", dictionary(&[TestTexture::solid("radar_Shop", 4, RED), TestTexture::solid("radar_home", 4, RED)]))
        .with("TLAD/pc/textures/blips.wtd", own(BLUE));
}

#[test]
fn the_marks_of_an_episode_have_its_folder_before_their_names()
{
    let files = install();
    let icons = map_icons(&files, None).expect("the marks are read");
    assert_eq!(names(&icons), ["radar_shop", "radar_home", "tlad/radar_shop", "tlad/episode_blip_1"]);
    assert_eq!(icons[0].picture, MapImage { width: 4, height: 4, rgba: [200, 10, 20, 255].repeat(16) });
    assert_eq!(icons[2].picture.rgba[..4], [10, 20, 200, 255]);
    assert_eq!((icons[3].picture.width, icons[3].picture.height), (8, 8));
    assert_eq!(icon_sources(&files).expect("the files"), ["pc/textures/blips.wtd", "TLAD/pc/textures/blips.wtd"]);
}

#[test]
fn only_what_is_asked_for_is_read_and_the_overlay_comes_first()
{
    let asked = ["radar_home", "tlad/episode_blip_1", "tbogt/episode_blip_1", "episode_blip_1"].map(str::to_string);
    let files = install().with("update/pc/textures/blips.wtd", dictionary(&[TestTexture::solid("radar_home", 4, BLUE)]));
    let icons = map_icons(&files, Some(&asked)).expect("the marks are read");
    assert_eq!(names(&icons), ["radar_home", "tlad/episode_blip_1"], "an episode that is not there has none");
    assert_eq!(icons[0].picture.rgba[..4], [10, 20, 200, 255]);
    let error = map_icons(&MemoryFiles::default(), Some(&asked)).expect_err("no file").to_string();
    assert!(error.contains("blips.wtd"), "{error}");
}

/// Runs only where `SA_MOD_MANAGER_REAL_GTA_IV_ROOT` names an install, which is
/// only read. With `SA_MOD_MANAGER_ICONS_TO` the marks are written into that
/// folder, to look at them.
#[test]
fn a_real_install_gives_all_its_marks()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_IV_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-iv map icons: skipped (SA_MOD_MANAGER_REAL_GTA_IV_ROOT is not set)");
        return;
    };
    let files = HostFileSource::new(&root);
    let icons = map_icons(&files, None).expect("the marks are read");
    let episodes = icons.iter().filter(|icon| return icon.name.contains('/')).count();
    eprintln!("map icons: {}, {episodes} of them in the episodes", icons.len());
    assert!(icons.len() - episodes >= 90 && icons.iter().any(|icon| return icon.name == "radar_roman"));
    if let Some(folder) = std::env::var_os("SA_MOD_MANAGER_ICONS_TO").map(PathBuf::from)
    {
        for MapIcon { name, picture } in &icons
        {
            let head = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", picture.width, picture.height);
            std::fs::write(folder.join(format!("{}.pam", name.replace('/', "-"))), [head.as_bytes(), &picture.rgba].concat()).expect("written");
        }
    }
}
