//! What a newer save did, over the upper left corner of the map: each thing that
//! was done, what is further along, and what opened. It stays until somebody closes
//! it, for they were playing when it came. The card of one time of playing lists what
//! that brought in the same way.

use eframe::egui::{self, Rect, pos2, vec2};
use super::MapAction;
use super::floating_windows::CHANGES_CARD;
use super::marker_card::{CARD_MARGIN, CARD_WIDTH};
use super::pickup_note::{NoteClick, pickup_note};
use super::session_card::session_card;
use super::marker_list::{BADGE_COLUMN, ROW_HEIGHT, RowLook, TEXT_COLUMN, marker_row};
use super::view_controls::{OVERLAY_MARGIN, PLATE_SIDE};
use super::super::cards::{floating_frame, overline};
use super::super::gain_line::gain_line;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::local_datetime;
use super::super::scroll_fade::show_faded_in_card;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapChanges, MapPanelState, MarkerKey, News, ShownMap};

const WIDTH: f32 = 300.0;

/// The list scrolls when it is longer than so many rows, or than this part of the map.
const MOST_ROWS: f32 = 6.0;
const MOST_OF_HEIGHT: f32 = 0.4;

pub(super) const SIGN_SIDE: f32 = 22.0;

/// Between the end of what a row says and the end of the row.
const ROW_END: f32 = 10.0;

/// Draw it, unless the card of a place needs the room. What the pointer is on is
/// marked on the map, so this comes before the map is drawn.
pub(super) fn changes_card(ui: &egui::Ui, canvas: Rect, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let has_card = panel.pins.selected_pin().is_some() || panel.selected_marker(map).is_some();
    if has_card && !fits_beside_a_card(canvas.width())
    {
        return None;
    }
    if panel.session.is_some()
    {
        return session_card(ui, canvas, panel, map);
    }
    if let Some(posed) = panel.picked_wanted.take()
    {
        panel.changes = MapChanges::posed(map, &posed);
    }
    let Some(changes) = panel.changes.take().filter(|changes| return !changes.all().is_empty()) else
    {
        panel.changes_beside = None;
        return None;
    };
    let mut action = None;
    let mut is_closed = false;
    if changes.is_unsaved && !panel.is_news_unfolded
    {
        let (right, click, wanted) = pickup_note(ui, canvas, map, &changes);
        panel.changes_beside = Some(right);
        panel.is_news_unfolded = click == Some(NoteClick::Unfold);
        panel.changes = Some(changes).filter(|_| return click != Some(NoteClick::Close));
        return wanted;
    }
    let right = over_corner(ui, canvas, |ui| {
        is_closed = head(ui, &changes);
        action = listed(ui, canvas, panel, map, &changes);
    });
    panel.changes_beside = Some(right);
    panel.changes = Some(changes).filter(|_| return !is_closed);
    // What comes after the card was closed is told in brief again.
    panel.is_news_unfolded &= !is_closed;
    return action;
}

/// Draw a card in the upper left corner, below the button there. Returns where it ends
/// to the right.
pub(super) fn over_corner(ui: &egui::Ui, canvas: Rect, contents: impl FnOnce(&mut egui::Ui)) -> f32
{
    let corner = pos2(canvas.left() + OVERLAY_MARGIN, canvas.top() + OVERLAY_MARGIN + PLATE_SIDE + 8.0);
    let card = egui::Area::new(egui::Id::new(CHANGES_CARD)).fixed_pos(corner).show(ui.ctx(), |ui| {
        floating_frame(ui).show(ui, |ui| {
            ui.set_width(WIDTH.min(canvas.width() - 4.0 * OVERLAY_MARGIN));
            // Else a list that grows keeps the height it had before.
            ui.set_max_height(canvas.height());
            contents(ui);
        });
    });
    return card.response.rect.right();
}

/// A row for each, and the way to see all of their places.
pub(super) fn listed(ui: &mut egui::Ui, canvas: Rect, panel: &mut MapPanelState, map: &ShownMap, changes: &MapChanges) -> Option<MapAction>
{
    let mut action = None;
    let most = (canvas.height() * MOST_OF_HEIGHT).min(MOST_ROWS * ROW_HEIGHT);
    show_faded_in_card(ui, egui::ScrollArea::vertical().id_salt("map_changes").max_height(most), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        action = rows(ui, panel, map, changes);
        without_places(ui, changes);
    });
    if changes.all().len() > 1
    {
        ui.add_space(2.0);
        if labeled_button(ui, Icon::WholeMap, "Show them all", Weight::Plain).explained(&hints::map::ALL_CHANGES).clicked()
        {
            panel.changes_in_view = true;
        }
    }
    return action;
}

/// What lies nowhere: a skill, or a sum of other things.
fn without_places(ui: &mut egui::Ui, changes: &MapChanges)
{
    if changes.elsewhere().is_empty()
    {
        return;
    }
    if !changes.all().is_empty()
    {
        ui.add_space(8.0);
    }
    overline(ui, &hints::map::CHANGES_ELSEWHERE);
    ui.add_space(2.0);
    for item in changes.elsewhere()
    {
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(BADGE_COLUMN - SMALL_SIGN / 2.0);
            let (sign, color) = if item.gained.is_none() { (Icon::Check, colors(ui).done) } else { (Icon::Telemetry, colors(ui).accent) };
            sign.show(ui, SMALL_SIGN, color);
            ui.add_space(TEXT_COLUMN - BADGE_COLUMN - SMALL_SIGN / 2.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                if let Some(gained) = &item.gained
                {
                    ui.label(theme::strong(ui, gained, theme::SMALL_SIZE).color(colors(ui).accent));
                    ui.add_space(8.0);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(item.name.as_str()).truncate());
                    ui.add(egui::Label::new(egui::RichText::new(item.category.as_str()).size(theme::SMALL_SIZE).color(colors(ui).faint)).truncate());
                });
            });
        });
        row.response.explained(hints::map::CHANGE_ELSEWHERE_ROW.named(item.name.as_str()));
        ui.add_space(4.0);
    }
}

/// The side of the tick before what has no marker.
const SMALL_SIGN: f32 = 16.0;

/// Whether the card of a place, at the other side of the map, leaves room for this one.
fn fits_beside_a_card(width: f32) -> bool
{
    return width >= WIDTH + CARD_WIDTH + PLATE_SIDE + 6.0 * CARD_MARGIN;
}

/// How much it is and since when, in the columns of the rows below. Returns whether it
/// was closed.
fn head(ui: &mut egui::Ui, changes: &MapChanges) -> bool
{
    let counts = changes.counts();
    let title = title(counts);
    let mut is_closed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(BADGE_COLUMN - SIGN_SIDE / 2.0);
        let (sign, color) = match counts
        {
            [0, 0, _] => (Icon::Flag, colors(ui).accent),
            [0, ..] => (Icon::Telemetry, colors(ui).accent),
            _ => (Icon::Check, colors(ui).done),
        };
        let (tile, on_tile) = ui.allocate_exact_size(vec2(SIGN_SIDE, SIGN_SIDE), egui::Sense::hover());
        on_tile.explained(hints::map::NEWS.named(title.as_str()));
        ui.painter().circle_filled(tile.center(), SIGN_SIDE / 2.0, color.gamma_multiply(0.22));
        sign.paint(ui.painter(), tile.center(), SIGN_SIDE * 0.72, color);
        ui.add_space(TEXT_COLUMN - BADGE_COLUMN - SIGN_SIDE / 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| {
                ui.label(theme::strong(ui, title.as_str(), theme::SUBTITLE_SIZE)).explained(hints::map::NEWS.named(title.as_str()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    is_closed = icon_button(ui, Icon::Close, &hints::map::CLOSE_NEWS).clicked();
                });
            });
            ui.label(theme::muted(ui, since(changes))).explained(&hints::map::NEWS);
        });
    });
    if let Some((before, after)) = changes.percent.as_ref().filter(|(before, after)| return before != after)
    {
        gain_line(ui, [TEXT_COLUMN, ROW_END], [before, after]);
    }
    ui.add_space(4.0);
    return is_closed;
}

/// The most that can be said of it. The rows below say the rest.
fn title(counts: [usize; 3]) -> String
{
    return match counts
    {
        [0, 0, opened] => format!("{opened} opened up"),
        [0, further, _] => format!("{further} further along"),
        [done, ..] => format!("{done} done"),
    };
}

/// What stands above the rows of one kind.
fn heading(news: News) -> &'static Hint
{
    return match news
    {
        News::Done => &hints::map::CHANGES_DONE,
        News::Further { .. } => &hints::map::CHANGES_FURTHER,
        News::Opened => &hints::map::CHANGES_OPENED,
    };
}

fn since(changes: &MapChanges) -> String
{
    return match (changes.since, changes.is_of_several)
    {
        (Some(unix), _) => format!("Since {}", local_datetime(unix)),
        (None, _) if changes.is_unsaved => "While you play, not saved yet".to_string(),
        (None, false) => "In your new save".to_string(),
        (None, true) => "In your last saves".to_string(),
    };
}

fn rows(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, changes: &MapChanges) -> Option<MapAction>
{
    let mut action = None;
    // The title is about the first kind, but that of a time of playing says when it was.
    let mut above = changes.all().first().filter(|_| return !changes.is_of_session).map(|change| return heading(change.news));
    let mut is_first = true;
    for change in changes.all()
    {
        let Some(marker) = map.model.markers.get(change.marker) else
        {
            continue;
        };
        let heading = heading(change.news);
        if above.replace(heading) != Some(heading)
        {
            ui.add_space(if is_first { 0.0 } else { 8.0 });
            overline(ui, heading);
            ui.add_space(2.0);
        }
        is_first = false;
        let steps = changes.steps_of(map, marker);
        let gained = match change.news
        {
            News::Further { was } => steps.map(|steps| return steps.in_words_from(was)),
            News::Done | News::Opened => None,
        };
        let is_selected = panel.selected.as_ref().is_some_and(|key| return key.is(marker));
        let row = marker_row(ui, map, marker, RowLook { is_selected, is_faded: false, is_lit: panel.under_pointer.iter().any(|key| return key.is(marker)), is_news: true, end: gained.as_deref().map(|words| return (words, colors(ui).accent)), near: None, search: "" });
        if row.hovered() || row.has_focus()
        {
            panel.pointed = Some(MarkerKey::of(marker));
        }
        if row.clicked()
        {
            action = Some(MapAction::GoTo(change.marker));
        }
    }
    return action;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn it_says_what_the_most_of_it_is()
    {
        assert_eq!(title([4, 1, 2]), "4 done");
        assert_eq!(title([0, 1, 2]), "1 further along");
        assert_eq!(title([0, 0, 2]), "2 opened up");
        assert_eq!(since(&MapChanges::default()), "In your new save");
        let mut several = MapChanges::default();
        several.is_of_several = true;
        assert_eq!(since(&several), "In your last saves");
        several.is_unsaved = true;
        assert_eq!(since(&several), "While you play, not saved yet");
    }

    /// Draw the card for two frames with the pointer there, and press it in the second.
    fn at(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, pointer: egui::Pos2, is_pressed: bool) -> Option<MapAction>
    {
        let canvas = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0));
        let button = |pressed: bool| {
            return egui::Event::PointerButton { pos: pointer, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        let mut action = None;
        for events in [vec![egui::Event::PointerMoved(pointer)], vec![button(true)], vec![button(false)]]
        {
            let events = if is_pressed { events } else { vec![egui::Event::PointerMoved(pointer)] };
            panel.pointed = None;
            let input = egui::RawInput { screen_rect: Some(canvas), events, ..egui::RawInput::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| action = changes_card(ui, canvas, panel, map).or(action.take()));
            });
        }
        return action;
    }

    #[test]
    fn what_was_picked_up_while_playing_is_a_note_until_somebody_unfolds_it()
    {
        let context = egui::Context::default();
        let mut map = sample_map();
        for marker in map.model.markers.iter_mut().take(1)
        {
            marker.state = crate::capabilities::world_map::MarkerState::Done;
        }
        let category = map.model.markers.first().expect("the sample has markers").category.clone();
        let mut panel = MapPanelState::default();
        panel.changes = MapChanges::posed(&map, &category);
        assert!(panel.changes.as_ref().is_some_and(|changes| return changes.is_unsaved), "one of them is done");
        at(&context, &mut panel, &map, pos2(890.0, 590.0), false);
        let area = |context: &egui::Context| return context.memory(|memory| return memory.area_rect(egui::Id::new(CHANGES_CARD))).expect("it is drawn");
        let note = area(&context);
        assert!(note.height() < 130.0, "it is slim: {note:?}");
        // The mark that unfolds it stands before the cross.
        at(&context, &mut panel, &map, pos2(note.right() - 60.0, note.top() + 28.0), true);
        assert!(panel.is_news_unfolded && panel.changes.is_some());
        at(&context, &mut panel, &map, pos2(890.0, 590.0), false);
        let card = area(&context);
        at(&context, &mut panel, &map, pos2(card.right() - 26.0, card.top() + 24.0), true);
        assert!(panel.changes.is_none() && !panel.is_news_unfolded, "the next one is told in brief again");
    }

    #[test]
    fn a_row_is_pointed_to_and_gone_to_and_the_card_closes()
    {
        let context = egui::Context::default();
        let map = sample_map();
        let mut panel = MapPanelState::default();
        panel.changes = Some(MapChanges::sample(&map, &[0, 1]));
        at(&context, &mut panel, &map, pos2(890.0, 590.0), false);
        let card = context.memory(|memory| return memory.area_rect(egui::Id::new(CHANGES_CARD))).expect("the card is drawn");
        assert!(card.top() > PLATE_SIDE && card.height() < 300.0, "{card:?}");
        // cast: allow a card is a few hundred points tall
        let heights = (0..card.height() as u16).step_by(8).map(|height| return pos2(card.center().x, card.top() + f32::from(height)));
        let mut rows = Vec::new();
        for pointer in heights
        {
            at(&context, &mut panel, &map, pointer, false);
            if let Some(key) = panel.pointed.take().filter(|key| return rows.last().is_none_or(|(last, _)| return last != key))
            {
                rows.push((key, pointer));
            }
        }
        let names: Vec<&str> = rows.iter().map(|(key, _)| return key.item.as_str()).collect();
        assert_eq!(names, ["tag-1", "tag-2"]);
        let (_, second) = rows.last().expect("there are two rows");
        assert!(matches!(at(&context, &mut panel, &map, *second, true), Some(MapAction::GoTo(1))));
        at(&context, &mut panel, &map, pos2(card.right() - 26.0, card.top() + 24.0), true);
        assert!(panel.changes.is_none(), "the cross closes it");
    }

    #[test]
    fn on_a_narrow_map_the_card_of_a_place_comes_first()
    {
        assert!(fits_beside_a_card(1100.0));
        assert!(!fits_beside_a_card(640.0));
    }
}
