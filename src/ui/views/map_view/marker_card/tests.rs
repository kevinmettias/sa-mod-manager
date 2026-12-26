use super::*;
use super::super::super::super::san_andreas_mod_ui::sample_map;

#[test]
fn the_link_names_the_game_and_keeps_the_dollar_sign_of_an_item()
{
    let map = sample_map();
    let mut marker = map.model.markers.first().expect("a marker").clone();
    marker.item_id = "stunt_jumps_$t000".to_string();
    assert_eq!(
        marker_command(Path::new("D:\\Games\\Saints Row 2"), &map, &marker),
        "sa-mod-manager map --install 'D:\\Games\\Saints Row 2' --marker 'demo:tags:stunt_jumps_$t000' --open"
    );
}

#[test]
fn the_link_names_a_save_the_user_picked()
{
    let mut map = sample_map();
    map.save.is_picked = true;
    let marker = map.model.markers.first().expect("a marker").clone();
    let command = marker_command(Path::new("X:/game"), &map, &marker);
    assert!(command.starts_with("sa-mod-manager map 'X:/saves/slot' --install 'X:/game' "), "{command}");
}

#[test]
fn an_apostrophe_in_a_folder_is_read_back_by_the_shell()
{
    assert_eq!(quoted("D:\\Kevin's games"), "\"D:\\Kevin's games\"");
    assert_eq!(quoted("D:\\Kevin's $ave"), "'D:\\Kevin''s $ave'");
}
