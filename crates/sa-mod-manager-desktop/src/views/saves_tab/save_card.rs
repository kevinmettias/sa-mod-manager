//! One save of a list: a piece of the map where it was made, what the game calls it, how
//! far it is and how long it was played, and what can be done with it.

use eframe::egui::{self, Align, CornerRadius, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2};
use super::super::chips::{badge, badge_width};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::local_datetime;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::map_view::saved_spot::{SpotPictures, told_spot};
use super::super::mod_tile::cut;
use super::super::progress_marks::paint_bar;
use super::super::save_picker::{campaign_color, readable_name};
use super::super::super::state::UiTab;
use super::super::super::window::{SavePlace, SaveTitle, SaveTitles, SavedSpots};
use crate::theme::{self, colors};
use std::path::{Path, PathBuf};

/// The picture of the land, and what is around it in the card.
const PICTURE: Vec2 = vec2(136.0, 80.0);
const SMALL_PICTURE: Vec2 = vec2(96.0, 68.0);
const EDGE: f32 = 6.0;
const BESIDE_PICTURE: f32 = 14.0;

/// A card without a picture, in a game that has no map.
const PLAIN_HEIGHT: f32 = 66.0;
const ICON_SIDE: f32 = 18.0;

/// A narrower list has smaller pictures.
const WIDE: f32 = 520.0;
/// From here on the buttons have words, and the name of the save still has its room. The
/// signs without words are those of the pages that they open.
const WITH_WORDS: f32 = 820.0;

/// The bar with the percentage before it.
const PERCENT_WIDTH: f32 = 56.0;
const BAR_HEIGHT: f32 = 6.0;
const LONGEST_BAR: f32 = 360.0;
const BETWEEN_LINES: f32 = 5.0;

/// What the user clicked beside a save, applied after the list is drawn.
pub(super) enum SaveAction
{
    Edit { place: SavePlace, shown: PathBuf },
    Show { place: SavePlace, tab: UiTab },
    /// Have the save set go on from this revision again.
    GoBack { set: String, revision: String },
}

/// What is known of the saves of the lists.
#[derive(Clone, Copy)]
pub(super) struct KnownOfSaves<'a>
{
    pub(super) titles: &'a SaveTitles,
    pub(super) spots: &'a SavedSpots,
    /// The one that Completion and Map show.
    pub(super) followed: Option<&'a SavePlace>,
}

/// One save of a list, wherever it lies.
pub(super) struct SaveLine<'a>
{
    pub(super) place: SavePlace,
    pub(super) written_unix: u64,
    pub(super) shown: &'a Path,
    /// The name of its file.
    pub(super) name: &'a str,
    /// Another one of the list was written in the same minute, so the seconds tell them apart.
    pub(super) has_twin: bool,
    /// When it was saved, and for an old one why it was kept.
    pub(super) told: String,
    pub(super) hint: String,
    /// An old revision has no Edit: a session goes on from the active one.
    pub(super) can_edit: bool,
    /// The set and the revision to go back to.
    pub(super) earlier: Option<[&'a str; 2]>,
}

/// Where the parts of a card are.
struct CardParts
{
    picture: Rect,
    words: Rect,
}

/// `29 Dec 2026, 01:37`, and `29 Dec 2026, 01:37:52` where that is not enough.
fn moment(unix: u64, with_seconds: bool) -> String
{
    let written = local_datetime(unix);
    // No time zone is some seconds off from another.
    return if with_seconds { format!("{written}:{:02}", unix % 60) } else { written };
}

/// Whether two of these moments are told alike.
pub(super) fn has_twin(unix: u64, all: &[u64]) -> bool
{
    let written = local_datetime(unix);
    return all.iter().filter(|other| return local_datetime(**other) == written).count() > 1;
}

impl SaveLine<'_>
{
    /// `pictures` is missing in a game that has no map.
    pub(super) fn show(self, ui: &mut egui::Ui, known: KnownOfSaves<'_>, pictures: Option<&mut SpotPictures<'_>>) -> Option<SaveAction>
    {
        let colors = colors(ui);
        let title = known.titles.of(&self.place, self.written_unix);
        let is_followed = known.followed == Some(&self.place);
        let is_wide = ui.available_width() >= WIDE;
        let picture = if is_wide { PICTURE } else { SMALL_PICTURE };
        let height = if pictures.is_some() { picture.y + 2.0 * EDGE } else { PLAIN_HEIGHT };
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        if !ui.is_rect_visible(area)
        {
            return None;
        }
        let ground = if is_followed
        {
            theme::mixed(colors.surface, colors.chosen, 0.6)
        }
        else
        {
            theme::mixed(colors.surface, colors.hovered, 0.5 * ui.ctx().animate_bool(response.id, ui.rect_contains_pointer(area)))
        };
        ui.painter().rect_filled(area.expand2(vec2(8.0, 0.0)), CornerRadius::same(theme::CONTROL_CORNER + 2), ground);

        let (commands, mut action) = self.commands(ui, area);
        let beside = if pictures.is_some() { picture.x + BESIDE_PICTURE } else { ICON_SIDE + BESIDE_PICTURE };
        let parts = CardParts {
            picture: Rect::from_min_size(pos2(area.left(), area.center().y - picture.y / 2.0), picture),
            words: Rect::from_min_max(pos2(area.left() + beside, area.top()), pos2((commands - 12.0).max(area.left() + beside), area.bottom())),
        };
        if let Some(pictures) = pictures
        {
            let spot = known.spots.of(&self.place, self.written_unix).flatten();
            let is_drawn = pictures.draw(ui, parts.picture, spot, ground);
            let place = spot.filter(|_| return is_drawn).map(told_spot).unwrap_or_default();
            let button = ui.interact(parts.picture, response.id.with("picture"), Sense::click());
            let button = button.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::saves::SAVE_PLACE.now(place));
            if button.clicked()
            {
                action = Some(SaveAction::Show { place: self.place.clone(), tab: UiTab::Map });
            }
        }
        else
        {
            let color = if is_followed { colors.accent } else { colors.muted };
            Icon::Saves.paint(ui.painter(), pos2(area.left() + ICON_SIDE / 2.0, area.center().y), ICON_SIDE, color);
        }
        let district = known.spots.of(&self.place, self.written_unix).flatten().and_then(|spot| return spot.area.as_deref());
        let words = SaveWords::of((self.name, &moment(self.written_unix, self.has_twin)), title, &self.told, district);
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words.title));
        let is_on_sign = words.show(ui, parts.words, title, is_followed);
        // A sign has something of its own to say, and one card at a time is enough.
        if !is_on_sign
        {
            let unread = title.and_then(|title| return title.unread.as_deref()).unwrap_or_default();
            response.explained(hints::saves::SAVE.named(words.title.as_str()).about(self.hint.as_str()).now(unread));
        }
        return action;
    }

    /// The buttons at the right end. Returns where they begin, and what was clicked.
    fn commands(&self, ui: &mut egui::Ui, area: Rect) -> (f32, Option<SaveAction>)
    {
        let mut action = None;
        let has_words = area.width() >= WITH_WORDS;
        let mut right = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
        right.spacing_mut().item_spacing.x = if has_words { 6.0 } else { 4.0 };
        let button = |ui: &mut egui::Ui, icon: Icon, hint: &'static Hint| {
            let button = if has_words { labeled_button(ui, icon, hint.name, Weight::Plain).explained(hint) } else { icon_button(ui, icon, hint) };
            return button.clicked();
        };
        for (icon, hint, tab) in [
            (Icon::Map, &hints::saves::ON_MAP, UiTab::Map),
            (Icon::Completion, &hints::saves::ON_CHECKLIST, UiTab::Completion),
        ]
        {
            if button(&mut right, icon, hint)
            {
                action = Some(SaveAction::Show { place: self.place.clone(), tab });
            }
        }
        if self.can_edit && button(&mut right, Icon::Edit, &hints::saves::EDIT)
        {
            action = Some(SaveAction::Edit { place: self.place.clone(), shown: self.shown.to_path_buf() });
        }
        if let Some([set, revision]) = self.earlier
            && button(&mut right, Icon::Clock, &hints::saves::GO_BACK)
        {
            action = Some(SaveAction::GoBack { set: set.to_string(), revision: revision.to_string() });
        }
        return (right.min_rect().left(), action);
    }
}

/// What a card says of its save.
#[derive(Debug, PartialEq)]
struct SaveWords
{
    title: String,
    /// The game's own percentage, and as a share of one.
    percent: Option<(String, f32)>,
    told: String,
}

impl SaveWords
{
    /// What the game calls the save, and else the name of its file. A name of thirty digits
    /// says nothing in a title, and stands in the hint: then it goes by the date.
    fn of((file_name, date): (&str, &str), title: Option<&SaveTitle>, told: &str, district: Option<&str>) -> Self
    {
        let unknown = SaveTitle::default();
        let title = title.unwrap_or(&unknown);
        if title.unread.is_some()
        {
            return Self { title: file_name.to_string(), percent: None, told: format!("Cannot be read  ·  {told}") };
        }
        let percent = title.percent.clone().zip(title.share());
        let is_readable = readable_name(file_name).is_some();
        let heading = match &title.name
        {
            Some(name) => name.clone(),
            None if !is_readable && percent.is_some() => date.to_string(),
            None => file_name.to_string(),
        };
        let parts = [
            Some(told.to_string()),
            title.played.clone(),
            district.map(|district| return format!("in {district}")),
            (title.name.is_some() && is_readable).then(|| return file_name.to_string()),
        ];
        return Self { title: heading, percent, told: parts.into_iter().flatten().collect::<Vec<_>>().join("  ·  ") };
    }

    /// One below the other, in the middle of the height. Returns whether the pointer rests
    /// on one of the signs beside the title.
    fn show(&self, ui: &mut egui::Ui, area: Rect, title: Option<&SaveTitle>, is_followed: bool) -> bool
    {
        let colors = colors(ui);
        let mut signs = Vec::new();
        // The saves of a game and its episodes lie together, and are told apart by this.
        if let Some(campaign) = title.and_then(|title| return title.campaign.as_ref())
        {
            signs.push((campaign.name.as_str(), theme::ink(ui, campaign_color(campaign)), &hints::saves::STORY));
        }
        if is_followed
        {
            signs.push(("Shown now", colors.accent, &hints::saves::SHOWN_NOW));
        }
        let taken: f32 = signs.iter().map(|(text, ..)| return badge_width(ui, text) + 8.0).sum();
        let color = if title.is_some_and(|title| return title.unread.is_some()) { colors.danger } else { colors.text };
        let heading = cut(ui, &self.title, theme::strong_font(ui.style(), theme::SUBTITLE_SIZE), color, (area.width() - taken).max(60.0));
        let small = egui::FontId::proportional(theme::SMALL_SIZE);
        let percent = self.percent.as_ref().map(|(percent, share)| {
            return (cut(ui, percent, theme::strong_font(ui.style(), theme::SMALL_SIZE), colors.text, PERCENT_WIDTH), *share);
        });
        let told = cut(ui, &self.told, small, colors.muted, area.width());
        let line = percent.as_ref().map_or(0.0, |(percent, _)| return percent.size().y + BETWEEN_LINES);
        let mut top = area.center().y - (heading.size().y + BETWEEN_LINES + line + told.size().y) / 2.0;

        let (across, down) = (heading.size().x, heading.size().y);
        ui.painter().galley(pos2(area.left(), top), heading, color);
        let beside = Rect::from_min_max(pos2(area.left() + across + 8.0, top), pos2(area.right().max(area.left() + across + 8.0), top + down));
        let mut row = ui.new_child(UiBuilder::new().max_rect(beside).layout(Layout::left_to_right(Align::Center)));
        row.spacing_mut().item_spacing.x = 8.0;
        let mut is_on_sign = false;
        for (text, color, hint) in signs
        {
            let sign = badge(&mut row, text, color).explained(hint.named(text));
            is_on_sign |= sign.hovered();
        }
        top += down + BETWEEN_LINES;
        if let Some((percent, share)) = percent
        {
            let height = percent.size().y;
            ui.painter().galley(pos2(area.left(), top), percent, colors.text);
            let width = (area.width() - PERCENT_WIDTH).clamp(0.0, LONGEST_BAR);
            let bar = Rect::from_min_size(pos2(area.left() + PERCENT_WIDTH, top + (height - BAR_HEIGHT) / 2.0 + 0.5), vec2(width, BAR_HEIGHT));
            paint_bar(ui.painter(), bar, share, [colors.done, colors.line]);
            top += height + BETWEEN_LINES;
        }
        ui.painter().galley(pos2(area.left(), top), told, colors.muted);
        return is_on_sign;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn two_saves_of_one_minute_are_told_apart_by_their_seconds()
    {
        let all = [1_798_536_050, 1_798_536_052, 1_798_530_000];
        assert_eq!(all.map(|unix| return has_twin(unix, &all)), [true, true, false]);
        let [first, second, alone] = all.map(|unix| return moment(unix, has_twin(unix, &all)));
        assert!(first.ends_with(":50") && second.ends_with(":52") && alone == local_datetime(1_798_530_000), "{first} {second} {alone}");
    }

    #[test]
    fn a_save_goes_by_what_the_game_calls_it()
    {
        let title = |name: Option<&str>, percent: Option<&str>| {
            return SaveTitle { name: name.map(str::to_string), percent: percent.map(str::to_string), ..SaveTitle::default() };
        };
        let played = SaveTitle { played: Some("2 h played".to_string()), ..title(None, Some("50%")) };
        let digits = format!("_{}.bbsave", "0123456789".repeat(3));
        for (file, title, [heading, percent, told]) in [
            ("SGTA50000", None, ["SGTA50000", "", "now  ·  in Hawick"]),
            ("SGTA50000", Some(title(Some("A Job"), Some("50.8%"))), ["A Job", "50.8%", "now  ·  in Hawick  ·  SGTA50000"]),
            ("GTASAsf1.b", Some(title(None, Some("3%"))), ["GTASAsf1.b", "3%", "now  ·  in Hawick"]),
            (digits.as_str(), Some(played), ["24 Dec 2026, 00:38", "50%", "now  ·  2 h played  ·  in Hawick"]),
            (digits.as_str(), Some(title(None, None)), [digits.as_str(), "", "now  ·  in Hawick"]),
            ("SGTA50000", Some(SaveTitle { unread: Some("cut off".to_string()), ..title(None, None) }), ["SGTA50000", "", "Cannot be read  ·  now"]),
        ]
        {
            let words = SaveWords::of((file, "24 Dec 2026, 00:38"), title.as_ref(), "now", Some("Hawick"));
            let shown = words.percent.as_ref().map_or("", |(percent, _)| return percent.as_str());
            assert_eq!([words.title.as_str(), shown, words.told.as_str()], [heading, percent, told], "{file}");
        }
    }
}
