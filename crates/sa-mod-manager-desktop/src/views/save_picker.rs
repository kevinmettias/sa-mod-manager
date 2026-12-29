//! The row above the checklist and the map that says which save they show, and
//! lets the user read another one without typing a path. A game that names its
//! saves by number is no help there, so such a save goes by its time.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Sense, pos2, vec2};
use super::super::window::{ManagerWindow, SaveLabel, SavePlace, SaveTitle, SaveTitles};
use super::cards::overline;
use super::chips::{Segment, badge, segments};
use super::fact_table::warning_ink;
use super::hint::{Explained, Said};
use super::hints;
use crate::capabilities::progress::{BesideSave, Campaign};
use crate::prelude::local_datetime;
use crate::workspace::SetRevisionSaves;
use super::icons::{ICON_SIDE, Icon, icon_button};
use super::compact_text::{as_sentence, fits_in, with_its_end};
use super::mod_tile::cut;
use super::moments::{ago, has_twin, moment};
use super::toolbar::{NAME_WIDTH, bar_title};
use crate::theme::{self, colors};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) const MENU_WIDTH: f32 = 400.0;
const MENU_HEIGHT: f32 = 420.0;
const LINE_HEIGHT: f32 = 30.0;

/// The names of the stories stand beside the save where this much room is left.
const CAMPAIGNS_ROOM: f32 = 620.0;

/// The room of the time at the right end of a line.
const TIME_ROOM: f32 = 150.0;

/// How much of a wide row the name of the save takes at the most.
const SHARE_OF_NAME: f32 = 0.36;
const LONGEST_NAME_WIDTH: f32 = 340.0;

/// With less room than this, nothing of why the save is shown could be read.
const LEAST_OF_ORIGIN: f32 = 80.0;

/// How many saves of a save set the list offers; the Saves tab has them all.
const LISTED_SET_SAVES: usize = 12;

/// What the user chose in the row, applied after it is drawn.
enum SaveChoice
{
    Newest,
    Save(SavePlace),
    Browse,
    Reload,
}

/// What the row shows about the panel below it.
pub(super) struct PickerStatus<'a>
{
    pub(super) shown: Option<&'a SaveLabel>,
    /// How the running game stands beside it.
    pub(super) beside: Option<BesideSave>,
    pub(super) is_loading: bool,
    /// What is being read, for the text beside the spinner.
    pub(super) reading: Option<&'static str>,
}

/// One save that can be picked.
struct OfferedSave
{
    name: String,
    /// What the game calls it and how far it is, once that was read.
    title: Option<String>,
    campaign: Option<Campaign>,
    /// When it was written, in seconds since 1970; 0 when nobody knows.
    unix: u64,
    place: SavePlace,
}

impl OfferedSave
{
    /// Its name and its time, each said once.
    fn line(&self) -> [String; 2]
    {
        return self.line_among(&[]);
    }

    /// The same in a list of saves that were written at these times: the game may write two
    /// within a minute.
    fn line_among(&self, all: &[u64]) -> [String; 2]
    {
        let time = if self.unix == 0 { String::new() } else { ago(self.unix) };
        let written = || return moment(self.unix, has_twin(self.unix, all));
        let name = self.title.as_deref().or_else(|| return readable_name(&self.name));
        return match name
        {
            Some(name) => [name.to_string(), if self.unix == 0 { time } else { written() }],
            None if self.unix == 0 => [self.name.clone(), time],
            None => [written(), time],
        };
    }
}

/// A save of the game's own folder as a list offers it to be opened.
pub(super) struct SaveToOpen
{
    path: PathBuf,
    /// The name of its file, for the hint.
    file: String,
    line: [String; 2],
    mark: Option<Color32>,
}

/// The saves one below the other, and the one that was clicked. The open one is marked.
pub(super) fn saves_to_open_lines(ui: &mut egui::Ui, saves: &[SaveToOpen], open: Option<&Path>) -> Option<PathBuf>
{
    let mut chosen = None;
    egui::ScrollArea::vertical().max_height(MENU_HEIGHT).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for save in saves
        {
            let [name, when] = &save.line;
            let line = save_line(ui, save.mark, [name, when], open.map(|open| return open == save.path.as_path()));
            if line.explained(hints::saves::OPEN_SAVE.named(name.as_str()).about(save.file.as_str())).clicked()
            {
                chosen = Some(save.path.clone());
            }
        }
    });
    return chosen;
}

/// The most letters a name has that a person gave or the game shows.
const LONGEST_NAME: usize = 28;

/// The name of a save file when it says something to the user: Saints Row 2 writes
/// thirty digits.
pub(super) fn readable_name(name: &str) -> Option<&str>
{
    return (name.chars().count() <= LONGEST_NAME).then_some(name);
}

/// A save in a list that goes by the time: when it was written, and the name of its file
/// where that says something.
pub(super) fn dated(unix: u64, file: &str) -> String
{
    return match (readable_name(file), unix)
    {
        (Some(name), 0) => name.to_string(),
        (Some(name), _) => format!("{}   {name}", local_datetime(unix)),
        (None, 0) => "A save without a date".to_string(),
        (None, _) => local_datetime(unix),
    };
}

/// A save in one line: what the game calls it and how far it is, or the name of its file,
/// and when it was written.
pub(super) fn told_of_save(titles: &SaveTitles, place: &SavePlace, unix: u64) -> String
{
    let name = place.file_name();
    let title = titles.of(place, unix).and_then(SaveTitle::line_among_others);
    if title.is_none() && unix == 0
    {
        return readable_name(&name).unwrap_or("The chosen file").to_string();
    }
    let line = OfferedSave { name, title, campaign: None, unix, place: place.clone() }.line();
    return line.into_iter().filter(|part| return !part.is_empty()).collect::<Vec<_>>().join("  \u{b7}  ");
}

impl ManagerWindow
{
    /// A save in one line, for a sentence about it.
    pub(super) fn told_of(&self, place: &SavePlace) -> String
    {
        return told_of_save(&self.save_titles, place, self.offered(place).map_or(0, |save| return save.unix));
    }

    /// The save with what the game calls it. Only what is drawn asks for that:
    /// it takes reading the save.
    fn titled(&self, save: OfferedSave) -> OfferedSave
    {
        let title = self.save_titles.of(&save.place, save.unix);
        if title.is_some_and(|title| return title.unread.is_some())
        {
            let name = readable_name(&save.name).unwrap_or("A save");
            return OfferedSave { title: Some(format!("{name} \u{b7} cannot be read")), ..save };
        }
        return OfferedSave { title: title.and_then(SaveTitle::line_among_others), campaign: title.and_then(|title| return title.campaign.clone()), ..save };
    }

    /// What the game calls the save that a page shows and when it was written,
    /// or as much of that as is known.
    pub(super) fn name_of_shown(&self, shown: &SaveLabel) -> String
    {
        let file = shown.file_name();
        let known = readable_name(&file).map_or_else(|| return origin_line(shown), str::to_string);
        let Some(save) = self.offered(&shown.place) else
        {
            return known;
        };
        let title = self.save_titles.of(&save.place, save.unix);
        let name = title.and_then(|title| return title.name.clone()).unwrap_or(known);
        let campaign = title.and_then(|title| return title.campaign.as_ref());
        let name = campaign.map_or(name.clone(), |campaign| return format!("{} \u{b7} {name}", campaign.name));
        return if save.unix == 0 { name } else { format!("{name} \u{b7} {}", ago(save.unix)) };
    }

    /// The save at this place, also one that the menu does not list: an older one of
    /// the save set, or a file from another folder.
    fn offered(&self, place: &SavePlace) -> Option<OfferedSave>
    {
        let listed = self.folder_saves().into_iter().find(|save| return save.place == *place);
        let in_set = || return offers_of(self.set_revisions()?).find(|save| return save.place == *place);
        return listed.or_else(in_set).or_else(|| {
            let unix = self.save_source.written_unix(place)?;
            return Some(OfferedSave { name: place.file_name(), title: None, campaign: None, unix, place: place.clone() });
        });
    }

    /// The saves in the game's own folder.
    fn folder_saves(&self) -> Vec<OfferedSave>
    {
        let files = self.save_panel.files.iter();
        let offered = files.map(|save| {
            let place = SavePlace::File(PathBuf::from(&save.path));
            return OfferedSave { name: save.name.clone(), title: None, campaign: None, unix: save.mtime_unix, place };
        });
        return offered.collect();
    }

    /// The latest saves of the profile's save set, to choose from beside the ones in
    /// the game's folder.
    fn set_saves(&self) -> Option<Vec<OfferedSave>>
    {
        return Some(offers_of(self.set_revisions()?).take(LISTED_SET_SAVES).collect());
    }

    /// What the profile's save set holds, the newest revision first.
    fn set_revisions(&self) -> Option<&[SetRevisionSaves]>
    {
        return match &self.save_panel.set
        {
            Some(Ok(Some(history))) => Some(&history.revisions),
            _ => None,
        };
    }

    pub(super) fn save_picker(&mut self, ui: &mut egui::Ui, status: &PickerStatus<'_>)
    {
        let mut choice = None;
        let shown_place = self.save_source.picked().or(status.shown.map(|save| return &save.place));
        let offered = shown_place.and_then(|place| return self.offered(place));
        // The save tells its name a moment later. The name of its file would stand there for
        // the blink of an eye until then.
        let is_name_awaited = offered.as_ref().is_some_and(|save| return self.save_titles.of(&save.place, save.unix).is_none());
        let offered = offered.map(|save| return self.titled(save));
        ui.horizontal(|ui| {
            let name = offered.as_ref().map_or_else(|| return picked_text(self.save_source.picked(), status.shown), |save| {
                let [name, _] = save.line();
                return name;
            });
            let room = (ui.available_width() * SHARE_OF_NAME).clamp(NAME_WIDTH, LONGEST_NAME_WIDTH);
            let title = bar_title(ui, "Save", if is_name_awaited { "\u{2026}" } else { &name }, room);
            let menu = ui.menu_button(title, |ui| choice = self.save_menu(ui));
            menu.response.explained(hints::saves::PICKER.now(name));
            if let Some(campaign) = offered.as_ref().and_then(|save| return save.campaign.as_ref())
            {
                choice = self.campaign_choice(ui, campaign).or(choice.take());
            }
            if icon_button(ui, Icon::Reload, &hints::saves::READ_AGAIN).clicked()
            {
                choice = Some(SaveChoice::Reload);
            }
            if let Some(save) = status.shown
            {
                self.protection_of(ui, &save.place, &save.file_name());
            }
            if status.is_loading
            {
                if let Some(reading) = status.reading
                {
                    let sign = ui.spinner();
                    let words = ui.label(theme::muted(ui, reading));
                    sign.union(words).explained(hints::saves::READING.now(reading));
                }
            }
            else if let Some(save) = status.shown
            {
                if let Some(doubt) = save.doubt
                {
                    let warning = egui::RichText::new("Damaged or changed by another program").color(warning_ink(ui));
                    ui.label(warning).explained(hints::saves::DAMAGED.now(as_sentence(doubt)));
                }
                if let Some(beside) = status.beside
                {
                    let color = colors(ui).accent;
                    ui.label(egui::RichText::new(told_beside(beside)).color(color)).explained(&hints::saves::COUNTED_ALONG);
                }
                let time = offered.as_ref().filter(|save| return save.unix != 0).map(|save| return ago(save.unix));
                // The origin is written to stand in a sentence; here it stands alone.
                let told: Vec<String> = [Some(origin_line(save)), time].into_iter().flatten().collect();
                if ui.available_width() >= LEAST_OF_ORIGIN
                {
                    let origin = ui.add(egui::Label::new(theme::muted(ui, told.join(" \u{b7} "))).truncate());
                    origin.explained(hints::saves::ORIGIN.now(save.place.describe()));
                }
            }
        });
        self.save_titles.read_wanted(ui.ctx(), &self.game_root());
        match choice
        {
            None => {}
            Some(SaveChoice::Newest) => self.choose_save(None),
            Some(SaveChoice::Save(place)) => self.choose_save(Some(place)),
            Some(SaveChoice::Browse) =>
            {
                if let Some(path) = rfd::FileDialog::new().set_title("Select a save file").pick_file()
                {
                    self.choose_save(Some(path.into()));
                }
            }
            Some(SaveChoice::Reload) => self.read_all_again(),
        }
    }

    /// Read the save and the game's files again, also when they have not changed.
    pub(super) fn read_all_again(&mut self)
    {
        self.map_panel.reload_from_files();
        self.game_icons.read_again();
        self.saves_changed_on_disk();
    }

    /// The saves in the game's own folder, the newest first, to open one of them.
    pub(super) fn saves_to_open(&self) -> Vec<SaveToOpen>
    {
        let mut saves = self.folder_saves();
        saves.sort_by_key(|save| return Reverse(save.unix));
        let written: Vec<u64> = saves.iter().map(|save| return save.unix).collect();
        let named = saves.into_iter().map(|save| {
            let save = self.titled(save);
            return SaveToOpen { line: save.line_among(&written), mark: save.campaign.as_ref().map(campaign_color), path: save.place.path(), file: save.name };
        });
        return named.collect();
    }

    /// The newest save that can be read, with its name and its time, where the one that is
    /// asked for cannot: a game that stops while it saves leaves a part of a file.
    pub(super) fn readable_instead(&self) -> Option<(SavePlace, [String; 2])>
    {
        let picked = self.save_source.picked();
        let mut saves = self.folder_saves();
        saves.extend(self.set_saves().unwrap_or_default());
        saves.sort_by_key(|save| return Reverse(save.unix));
        let mut is_another = picked.is_some();
        for save in saves.into_iter().filter(|save| return picked != Some(&save.place))
        {
            let title = self.save_titles.of(&save.place, save.unix)?;
            if title.line().is_some()
            {
                let save = self.titled(save);
                let line = save.line();
                return is_another.then_some((save.place, line));
            }
            is_another |= title.unread.is_some();
        }
        return None;
    }

    /// Whether it is known that there is no save that could be shown.
    pub(crate) fn has_no_save(&self) -> bool
    {
        let is_listed = self.save_panel.policy.is_some() && self.save_panel.files_error.is_none();
        let is_empty = self.save_panel.files.is_empty() && self.set_saves().is_none_or(|saves| return saves.is_empty());
        return is_listed && is_empty && self.save_source.picked().is_none();
    }

    /// The newest save of each story that has any, in the order of the package.
    fn newest_of_campaigns(&self) -> Vec<(Campaign, OfferedSave)>
    {
        let mut newest: Vec<(Campaign, OfferedSave)> = Vec::new();
        for save in self.folder_saves().into_iter().map(|save| return self.titled(save))
        {
            let Some(campaign) = save.campaign.clone() else
            {
                continue;
            };
            match newest.iter_mut().find(|(known, _)| return *known == campaign)
            {
                Some((_, known)) if known.unix < save.unix => *known = save,
                Some(_) => {}
                None => newest.push((campaign, save)),
            }
        }
        newest.sort_by_key(|(campaign, _)| return campaign.order);
        return newest;
    }

    /// Which of the game's stories the save belongs to, and a click to each of the
    /// others: it shows their newest save.
    fn campaign_choice(&self, ui: &mut egui::Ui, shown: &Campaign) -> Option<SaveChoice>
    {
        let newest = self.newest_of_campaigns();
        if newest.len() < 2 || ui.available_width() < CAMPAIGNS_ROOM
        {
            badge(ui, &shown.name, campaign_color(shown)).explained(hints::saves::STORY.named(shown.name.as_str()));
            return None;
        }
        let stories: Vec<Segment<'_>> = newest
            .iter()
            .map(|(campaign, _)| return Segment { name: &campaign.name, mark: campaign_color(campaign), is_chosen: campaign == shown })
            .collect();
        let mut choice = None;
        for (response, (campaign, save)) in segments(ui, &stories).into_iter().zip(&newest)
        {
            if campaign == shown
            {
                response.explained(hints::saves::STORY.named(campaign.name.as_str()));
                continue;
            }
            let [title, when] = save.line();
            let said = hints::saves::OTHER_STORY.named(campaign.name.as_str()).now(format!("Its newest save is {title}, {when}"));
            if response.explained(said).clicked()
            {
                choice = Some(SaveChoice::Save(save.place.clone()));
            }
        }
        return choice;
    }

    fn save_menu(&self, ui: &mut egui::Ui) -> Option<SaveChoice>
    {
        let mut choice = None;
        let picked = self.save_source.picked();
        ui.set_width(MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 1.0;
        if save_line(ui, None, ["The newest save", "follows the game"], Some(picked.is_none())).explained(&hints::saves::NEWEST).clicked()
        {
            choice = Some(SaveChoice::Newest);
        }
        let folder: Vec<OfferedSave> = self.folder_saves().into_iter().map(|save| return self.titled(save)).collect();
        let mut groups = by_campaign(folder);
        groups.extend(self.set_saves().map(|saves| return (hints::saves::KEPT_FOR_PROFILE.name.to_string(), saves)));
        egui::ScrollArea::vertical().max_height(MENU_HEIGHT).show(ui, |ui| {
            for (name, saves) in groups.into_iter().filter(|(_, saves)| return !saves.is_empty())
            {
                ui.add_space(8.0);
                overline(ui, said_of_group(&name));
                let written: Vec<u64> = saves.iter().map(|save| return save.unix).collect();
                for save in saves
                {
                    let save = self.titled(save);
                    let [name, when] = save.line_among(&written);
                    let mark = save.campaign.as_ref().map(campaign_color);
                    let line = save_line(ui, mark, [&name, &when], Some(picked == Some(&save.place)));
                    if line.explained(hints::saves::SHOW_SAVE.named(name.as_str()).about(save.name.as_str())).clicked()
                    {
                        choice = Some(SaveChoice::Save(save.place));
                    }
                }
            }
        });
        ui.separator();
        if save_line(ui, None, ["Another file\u{2026}", ""], Some(false)).explained(&hints::saves::OTHER_FILE).clicked()
        {
            choice = Some(SaveChoice::Browse);
        }
        if choice.is_some()
        {
            ui.close_menu();
        }
        return choice;
    }
}

/// What is said of the heading over a group of saves in the menu.
fn said_of_group(name: &str) -> Said<'_>
{
    for hint in [&hints::saves::IN_GAME_FOLDER, &hints::saves::KEPT_FOR_PROFILE]
    {
        if hint.name == name
        {
            return Said::from(hint);
        }
    }
    return hints::saves::OF_ONE_STORY.named(name);
}

/// The saves of the game's folder, those of each story by themselves.
fn by_campaign(saves: Vec<OfferedSave>) -> Vec<(String, Vec<OfferedSave>)>
{
    let mut groups: BTreeMap<Option<Campaign>, Vec<OfferedSave>> = BTreeMap::new();
    for save in saves
    {
        groups.entry(save.campaign.clone()).or_default().push(save);
    }
    let name = |campaign: Option<Campaign>| return campaign.map_or_else(|| return hints::saves::IN_GAME_FOLDER.name.to_string(), |campaign| return campaign.name);
    return groups.into_iter().map(|(campaign, saves)| return (name(campaign), saves)).collect();
}

/// What the saves of a story are marked with.
pub(super) fn campaign_color(campaign: &Campaign) -> Color32
{
    let [red, green, blue] = campaign.color;
    return Color32::from_rgb(red, green, blue);
}

/// One save in the menu, with the mark of its story and its time at the right. `picked` is
/// whether it is the ticked one, and nothing in a list without a tick, which keeps no room
/// for it.
fn save_line(ui: &mut egui::Ui, mark: Option<Color32>, [name, when]: [&str; 2], picked: Option<bool>) -> egui::Response
{
    let is_picked = picked == Some(true);
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_picked, name));
    let colors = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    if is_picked || is_near
    {
        let fill = if is_picked { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(line, CornerRadius::same(theme::CONTROL_CORNER), fill);
    }
    let middle = line.center().y;
    if is_picked
    {
        Icon::Check.paint(ui.painter(), pos2(line.left() + 8.0 + ICON_SIDE / 2.0, middle), ICON_SIDE, colors.accent);
    }
    if let Some(mark) = mark
    {
        let stripe = egui::Rect::from_min_max(pos2(line.left() + 1.0, line.top() + 6.0), pos2(line.left() + 4.0, line.bottom() - 6.0));
        ui.painter().rect_filled(stripe, CornerRadius::same(1), mark);
    }
    let left = line.left() + if picked.is_some() { 14.0 + ICON_SIDE } else { 10.0 };
    let font = if is_picked { theme::strong_font(ui.style(), theme::BODY_SIZE) } else { FontId::proportional(theme::BODY_SIZE) };
    let room = line.right() - TIME_ROOM - left;
    let name = ui.fonts(|fonts| return with_its_end(name, fits_in(fonts, &font, room)));
    let name = cut(ui, &name, font, colors.text, room);
    ui.painter().galley(pos2(left, middle - name.size().y / 2.0), name, colors.text);
    let place = egui::Rect::from_min_max(pos2(line.right() - TIME_ROOM, line.top()), pos2(line.right() - 10.0, line.bottom()));
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)));
    side.add(egui::Label::new(theme::muted(&side, when)).selectable(false));
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// How the running game stands beside its save: `3 not saved yet`.
pub(super) fn told_beside(beside: BesideSave) -> String
{
    return if beside.only_saved == 0 { format!("{} not saved yet", beside.not_saved) } else { "As the game stands now".to_string() };
}

/// Why this save is shown, to stand by itself: `Newest save in the game's save folder`.
pub(super) fn origin_line(save: &SaveLabel) -> String
{
    return as_sentence(&save.origin).trim_end_matches('.').to_string();
}

/// The name of a save of which nothing but its file is known.
fn picked_text(picked: Option<&SavePlace>, shown: Option<&SaveLabel>) -> String
{
    let file = picked.map(SavePlace::file_name).or_else(|| return shown.map(SaveLabel::file_name));
    return file.map_or("The newest".to_string(), |file| return readable_name(&file).unwrap_or("A save").to_string());
}

/// The saves of a save set as the picker offers them. Where nothing recorded when a save
/// was written, the set knows when it took it in.
fn offers_of(revisions: &[SetRevisionSaves]) -> impl Iterator<Item = OfferedSave>
{
    return revisions.iter().flat_map(|revision| {
        return revision.saves.iter().map(|save| {
            let unix = if save.written_unix == 0 { revision.captured_unix } else { save.written_unix };
            let place = SavePlace::InSet(save.save.clone());
            return OfferedSave { name: save.save.file_name().to_string(), title: None, campaign: None, unix, place };
        });
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::shown_words::{press, shown_words};
    use crate::workspace::{ListedSetSave, SaveFile, SetSave};

    fn line(name: &str, unix: u64) -> [String; 2]
    {
        return OfferedSave { name: name.to_string(), title: None, campaign: None, unix, place: SavePlace::File(PathBuf::from(name)) }.line();
    }

    #[test]
    fn a_save_is_named_by_its_file_or_by_its_time()
    {
        let time = local_datetime(1_800_000_000);
        assert_eq!(line("GTASAsf1.b", 1_800_000_000), ["GTASAsf1.b".to_string(), time.clone()]);
        let digits = "0123456789".repeat(3);
        let [name, _] = line(&digits, 1_800_000_000);
        assert_eq!(name, time, "thirty digits say nothing");
        assert_eq!(line(&digits, 0), [digits.clone(), String::new()], "until nothing else is known");
        assert_eq!(line("GTASAsf1.b", 0), ["GTASAsf1.b".to_string(), String::new()]);
        let place = SavePlace::File(PathBuf::from(&digits));
        let known = OfferedSave { name: digits, title: Some("50%".to_string()), campaign: None, unix: 1_800_000_000, place };
        assert_eq!(known.line(), ["50%".to_string(), time], "what the game calls it says more than the file");
        let [_, when] = known.line_among(&[1_800_000_000, 1_800_000_002]);
        assert!(when.ends_with(":00") && when.len() > known.line()[1].len(), "another was written in the same minute: {when}");
    }

    #[test]
    fn a_save_in_a_sentence_goes_by_its_time_and_not_by_thirty_digits()
    {
        let (digits, time) = ("0123456789".repeat(3), local_datetime(1_800_000_000));
        assert_eq!([dated(1_800_000_000, &digits), dated(0, &digits)], [time.clone(), "A save without a date".to_string()]);
        assert_eq!([dated(1_800_000_000, "GTASAsf1.b"), dated(0, "GTASAsf1.b")], [format!("{time}   GTASAsf1.b"), "GTASAsf1.b".to_string()]);
        let told = |file: &str, unix: u64| return told_of_save(&SaveTitles::default(), &SavePlace::File(PathBuf::from(file)), unix);
        assert_eq!([told("GTASAsf1.b", 0), told(&digits, 0)], ["GTASAsf1.b", "The chosen file"]);
        assert_eq!(told("GTASAsf1.b", 1_800_000_000), format!("GTASAsf1.b  \u{b7}  {time}"));
        assert!(told(&digits, 1_800_000_000).starts_with(&time) && !told(&digits, 1_800_000_000).contains(&digits));
    }

    #[test]
    fn a_save_that_the_menu_does_not_list_is_named_as_well()
    {
        let root = crate::test_support::test_fixture_root("picker-elsewhere");
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        let digits = "0123456789".repeat(3);
        let path = root.join(&digits);
        std::fs::write(&path, sample_save()).expect("write a save");
        ui.save_source.pick(path.clone());
        let time = ui.save_source.written_unix(&SavePlace::File(path.clone())).expect("the file has a time");
        let offered = ui.offered(&SavePlace::File(path)).expect("the picked file");
        assert_eq!(offered.line()[0], local_datetime(time), "nobody reads thirty digits");
        let another = SavePlace::File(root.join(&digits).join(&digits));
        assert!(ui.offered(&another).is_none());
        assert_eq!(picked_text(Some(&another), None), "A save", "until something is known of it");
        assert_eq!(picked_text(None, None), "The newest");
        std::fs::remove_dir_all(&root).expect("clean up");
    }

    #[test]
    fn a_save_of_a_set_goes_by_the_time_that_is_known()
    {
        let saves = |revision: &str, written_unix: u64| {
            let save = SetSave {
                game_root: PathBuf::new(),
                set: "main".to_string(),
                revision: revision.to_string(),
                folder: "saves".to_string(),
                file: "deeper/one".to_string(),
            };
            let saves = vec![ListedSetSave { save, bytes: 7, written_unix, content: PathBuf::new() }];
            return SetRevisionSaves { id: revision.to_string(), captured_unix: 9, reason: String::new(), is_active: false, saves };
        };
        let offered: Vec<_> = offers_of(&[saves("new", 5), saves("old", 0)]).map(|save| return (save.name, save.unix)).collect();
        assert_eq!(offered, [("one".to_string(), 5), ("one".to_string(), 9)]);
    }

    fn sample_save() -> Vec<u8>
    {
        let sample = crate::test_support::repository_root().join("packages/saints-row-2/fixtures/progress_fixture.bbsave");
        return std::fs::read(sample).expect("read the sample save");
    }

    #[test]
    fn the_editor_lists_the_saves_of_the_game_and_opens_the_one_clicked()
    {
        let root = crate::test_support::test_fixture_root("picker-editor");
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        for name in ["first.bbsave", "second.bbsave"]
        {
            let path = root.join(name);
            std::fs::write(&path, sample_save()).expect("write a save");
            ui.save_panel.files.push(SaveFile { name: name.to_string(), path: path.display().to_string(), size: 0, mtime_unix: 0, slot: None });
        }
        ui.save_editor.open = true;
        let words = shown_words(|context| ui.save_editor_window(context));
        assert!(words.contains("first.bbsave") && words.contains("Open a save"), "{words}");
        press(|context| ui.save_editor_window(context), "second.bbsave");
        let opened = ui.save_editor.loaded.as_ref().map(|loaded| return loaded.path.clone());
        assert_eq!(opened, Some(root.join("second.bbsave")), "{:?}", ui.save_editor.error);
        std::fs::remove_dir_all(&root).expect("clean up");
    }

    #[test]
    fn a_save_that_can_be_read_is_offered_in_place_of_a_broken_one()
    {
        let root = crate::test_support::test_fixture_root("picker-instead");
        let whole = sample_save();
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        let mut put = |name: &str, bytes: &[u8], mtime_unix: u64| {
            let path = root.join(name);
            std::fs::write(&path, bytes).expect("write a save");
            return SaveFile { name: name.to_string(), path: path.display().to_string(), size: 0, mtime_unix, slot: None };
        };
        let [old, whole, half] = [put("old.bbsave", &whole, 10), put("whole.bbsave", &whole, 20), put("half.bbsave", &[0; 9], 30)];
        let instead = |ui: &mut ManagerWindow| {
            let started = std::time::Instant::now();
            loop
            {
                ui.save_titles.read_wanted(&egui::Context::default(), &root);
                // An answer that comes in below is one that `found` does not know yet.
                let was_loading = ui.save_titles.is_loading();
                let found = ui.readable_instead();
                // What it asked for just now is read next.
                ui.save_titles.read_wanted(&egui::Context::default(), &root);
                if !was_loading && !ui.save_titles.is_loading()
                {
                    return found.map(|(place, _)| return place.path().display().to_string());
                }
                assert!(started.elapsed() < std::time::Duration::from_secs(60), "the saves were never read");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        };

        ui.save_panel.files = vec![whole.clone(), old.clone()];
        assert_eq!(instead(&mut ui), None, "the newest save is not what is broken");
        ui.save_panel.files.push(half);
        assert_eq!(instead(&mut ui), Some(whole.path.clone()));
        ui.save_source.pick(PathBuf::from(&whole.path));
        assert_eq!(instead(&mut ui), Some(old.path), "another one than the chosen save that failed");
        std::fs::remove_dir_all(&root).expect("clean up");
    }
}
