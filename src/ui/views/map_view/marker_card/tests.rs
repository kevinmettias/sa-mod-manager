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

/// Draw the note of the sample's first marker once, with these events.
fn note_frame(context: &egui::Context, note: &str, events: Vec<egui::Event>) -> Option<String>
{
    let map = sample_map();
    let marker = map.model.markers.first().expect("a marker");
    let mut written = None;
    let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
        egui::CentralPanel::default().show(context, |ui| {
            written = note_field(ui, marker, note, 1);
        });
    });
    return written;
}

#[test]
fn a_note_that_is_emptied_keeps_its_field_and_the_keyboard()
{
    let context = egui::Context::default();
    let marker = sample_map().model.markers.first().expect("a marker").clone();
    let field = egui::Id::new(("map_item_note", 1u32, &marker.category, &marker.item_id)).with("text");
    note_frame(&context, "x", Vec::new());
    context.memory_mut(|memory| memory.request_focus(field));
    let backspace = egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let emptied = note_frame(&context, "x", vec![backspace]);
    assert_eq!(emptied.as_deref(), Some(""));
    // The empty note is gone from the file, and the user goes on typing.
    let written = note_frame(&context, "", vec![egui::Event::Text("new".to_string())]);
    assert_eq!(written.as_deref(), Some("new"));
    assert_eq!(context.memory(|memory| return memory.focused()), Some(field));
}
