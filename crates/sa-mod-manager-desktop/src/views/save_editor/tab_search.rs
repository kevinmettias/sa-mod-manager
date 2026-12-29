//! The search on each page of the save editor, and Ctrl+F, which leads to it.

use eframe::egui::{self, Id, Key, Modifiers, Response};
use super::super::hint::Said;
use super::super::search_field::search_field;

fn wanted() -> Id
{
    return Id::new("save_editor_search_wanted");
}

/// Take Ctrl+F before the page behind the editor does, which would get all that is typed
/// next. The search of the editor has the keyboard then, unless something `is_asked` over it.
pub(crate) fn take_find_key(context: &egui::Context, is_asked: bool)
{
    if context.input_mut(|input| return input.consume_key(Modifiers::COMMAND, Key::F)) && !is_asked
    {
        context.data_mut(|data| data.insert_temp(wanted(), true));
    }
}

/// The search of the page that is open in the editor.
pub(super) fn tab_search<'a>(ui: &mut egui::Ui, search: &mut String, width: f32, said: impl Into<Said<'a>>) -> Response
{
    let field = search_field(ui, search, width, said);
    if ui.data_mut(|data| return data.remove_temp::<bool>(wanted())).is_some()
    {
        field.request_focus();
    }
    return field;
}

/// A page without a search leaves the key to nobody.
pub(super) fn forget_find_key(context: &egui::Context)
{
    context.data_mut(|data| data.remove::<bool>(wanted()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Draw a page behind the editor and the editor, which may have a search. Says which of
    /// the two fields has the keyboard afterwards.
    fn focused(context: &egui::Context, key: Option<Key>, is_asked: bool, has_search: bool) -> [bool; 2]
    {
        let modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
        let events = key.map(|key| return egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        let input = egui::RawInput { modifiers, events: events.into_iter().collect(), ..egui::RawInput::default() };
        let mut focused = [false; 2];
        let _ = context.run(input, |context| {
            take_find_key(context, is_asked);
            egui::CentralPanel::default().show(context, |ui| {
                let behind = ui.add(egui::TextEdit::singleline(&mut String::new()).id(Id::new("behind")));
                if ui.input_mut(|input| return input.consume_key(Modifiers::COMMAND, Key::F))
                {
                    behind.request_focus();
                }
                let own = has_search.then(|| return tab_search(ui, &mut String::new(), 100.0, &super::super::super::hints::save_editor::SEARCH_PAGE));
                forget_find_key(context);
                focused = [behind.has_focus(), own.is_some_and(|own| return own.has_focus())];
            });
        });
        return focused;
    }

    #[test]
    fn ctrl_f_leads_to_the_search_of_the_editor_and_never_behind_it()
    {
        let context = egui::Context::default();
        assert_eq!(focused(&context, None, false, true), [false, false]);
        assert_eq!(focused(&context, Some(Key::F), true, true), [false, false], "a question over it is answered first");
        assert_eq!(focused(&context, Some(Key::F), false, false), [false, false], "this page has no search");
        assert_eq!(focused(&context, None, false, true), [false, false], "and the next one does not get the key late");
        focused(&context, Some(Key::F), false, true);
        assert_eq!(focused(&context, None, false, true), [false, true]);
    }
}
