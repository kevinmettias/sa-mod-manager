//! What the pages are put together from: the head of a page, cards that fold,
//! the lines of a list, facts with their names, and tiles with a figure.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, Response, Sense, Stroke, StrokeKind, pos2, vec2};
use super::cards::{card, card_frame, heading, overline, paint_fold_mark};
use super::chips::badge;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::mod_tile::cut;
use crate::theme::{self, colors};

const HEAD_HEIGHT: f32 = 48.0;
const FOLD_HEIGHT: f32 = 52.0;
const LINE_HEIGHT: f32 = 44.0;
const FACT_HEIGHT: f32 = 18.0;
const HEADING_HEIGHT: f32 = 20.0;

/// The room between the folds of a group, and between the lines of a list.
const FOLD_GAP: f32 = 6.0;
const LINE_GAP: f32 = 2.0;

/// The room at the left of a fold for the tile with its icon.
const TILE_SIDE: f32 = 30.0;
const TILE_ROOM: f32 = 56.0;

/// The names of facts stand in a column this wide.
pub(super) const FACT_NAME: f32 = 130.0;

const FIGURE_HEIGHT: f32 = 62.0;
const FIGURE_LEAST_WIDTH: f32 = 128.0;
const FIGURE_GAP: f32 = 8.0;

/// The room above the words that stand in place of a list.
const EMPTY_LIST_TOP: f32 = 64.0;

/// What stands in the place of a list without entries, and what to do about it.
pub(super) fn nothing_here(ui: &mut egui::Ui, title: &str, advice: &str)
{
    ui.add_space(EMPTY_LIST_TOP);
    ui.vertical_centered(|ui| {
        ui.label(theme::strong(ui, title, theme::SUBTITLE_SIZE));
        ui.label(theme::muted(ui, advice));
    });
}

/// The name of a page and what it is for, with its commands at the right. The
/// command drawn first stands furthest to the right.
pub(super) fn page_head<'a>(ui: &mut egui::Ui, title: impl Into<Said<'a>>, told: &str, commands: impl FnOnce(&mut egui::Ui))
{
    let title = title.into();
    let (words, response) = with_commands(ui, HEAD_HEIGHT, commands);
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title.name()));
    paint_words(ui, words, [title.name(), told], theme::TITLE_SIZE);
    response.titled(title.now(told));
    ui.add_space(4.0);
}

/// A card with its heading.
pub(super) fn titled_card<'a, Drawn>(ui: &mut egui::Ui, icon: Icon, title: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> Drawn
{
    return card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        low_line(ui, HEADING_HEIGHT, |ui| {
            heading(ui, icon, title);
        });
        return draw(ui);
    });
}

/// Things beside each other on a line that is no taller than they are: a line
/// is as tall as a button otherwise.
fn low_line(ui: &mut egui::Ui, height: f32, draw: impl FnOnce(&mut egui::Ui))
{
    ui.scope(|ui| {
        let usual = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = height;
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = usual;
            draw(ui);
        });
    });
}

/// Cards that belong together, under a heading of their own.
pub(super) fn card_group<'a>(ui: &mut egui::Ui, title: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui))
{
    ui.add_space(4.0);
    overline(ui, title);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = FOLD_GAP;
        draw(ui);
    });
}

/// The lines of a list, close to each other.
pub(super) fn list_lines(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = LINE_GAP;
        draw(ui);
    });
}

/// A field for one line of text, with the text in the middle of its height.
pub(super) fn text_field(text: &mut String) -> egui::TextEdit<'_>
{
    return egui::TextEdit::singleline(text).vertical_align(Align::Center).margin(Margin::symmetric(9, 4));
}

/// How high a line in small letters of one width is. A list that draws only the lines in sight has to know it exactly,
/// or it shows too few of them and ends in empty room.
pub(super) fn code_line_height(ui: &egui::Ui) -> f32
{
    return ui.fonts(|fonts| return fonts.row_height(&egui::FontId::monospace(theme::SMALL_SIZE)));
}

/// Words that tell what something is for, over the whole width.
pub(super) fn told(ui: &mut egui::Ui, text: &str)
{
    told_line(ui, text);
}

/// The same for words that a hint explains.
pub(super) fn told_line(ui: &mut egui::Ui, text: &str) -> Response
{
    return ui.add(egui::Label::new(theme::muted(ui, text)).wrap());
}

/// Words in a column of `width`, at its left side.
pub(super) fn left_label<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, width: f32) -> Response
{
    let said = said.into();
    let color = colors(ui).muted;
    let words = cut(ui, said.name(), egui::FontId::proportional(theme::SMALL_SIZE), color, width);
    let (area, response) = ui.allocate_exact_size(vec2(width, words.size().y), Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, said.name()));
    ui.painter().galley(area.min, words, color);
    return response.titled(said);
}

/// A fact with its name before it. What does not fit is told on hovering.
pub(super) fn fact_line<'a>(ui: &mut egui::Ui, name: impl Into<Said<'a>>, value: &str)
{
    let name = name.into();
    low_line(ui, FACT_HEIGHT, |ui| {
        left_label(ui, name.clone(), FACT_NAME);
        ui.add(egui::Label::new(egui::RichText::new(value).size(theme::SMALL_SIZE)).truncate()).titled(name);
    });
}

/// A card that shows only its title until somebody opens it.
pub(super) struct FoldCard<'a>
{
    icon: Icon,
    title: Said<'a>,
    told: &'a str,
    key: Option<&'a str>,
    color: Option<Color32>,
    is_asked_for: bool,
    /// What is told of it is the beginning of what it holds.
    is_told_inside: bool,
}

/// Where the names of the cards are kept that a picture is to show unfolded.
const OPEN_CARDS: &str = "open_cards";

/// Unfold these cards, by their keys or titles, wherever they are drawn.
pub(crate) fn open_cards(context: &egui::Context, cards: &[String])
{
    if !cards.is_empty()
    {
        context.data_mut(|data| data.insert_temp(egui::Id::new(OPEN_CARDS), cards.to_vec()));
    }
}

/// `title` says what the card holds and `told` what it is for or how it stands.
pub(super) fn fold_card<'a>(icon: Icon, title: impl Into<Said<'a>>, told: &'a str) -> FoldCard<'a>
{
    return FoldCard { icon, title: title.into(), told, key: None, color: None, is_asked_for: false, is_told_inside: false };
}

impl<'a> FoldCard<'a>
{
    /// Remember whether it is open under `key`, for a title that changes.
    pub(super) fn keyed(mut self, key: &'a str) -> Self
    {
        self.key = Some(key);
        return self;
    }

    pub(super) fn colored(mut self, color: Color32) -> Self
    {
        self.color = Some(color);
        return self;
    }

    /// Somebody was led to this card: open it, and bring it into view.
    pub(super) fn asked_for(mut self, is_asked_for: bool) -> Self
    {
        self.is_asked_for = is_asked_for;
        return self;
    }

    /// The open card says what is told of it in full, so its head need not.
    pub(super) fn told_inside(mut self) -> Self
    {
        self.is_told_inside = true;
        return self;
    }

    pub(super) fn show<Drawn>(mut self, ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> Option<Drawn>
    {
        let id = ui.make_persistent_id(("fold_card", self.key.unwrap_or(self.title.name())));
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let is_wanted = |name: &str| return ui.data(|data| return data.get_temp::<Vec<String>>(egui::Id::new(OPEN_CARDS))).is_some_and(|cards| return cards.iter().any(|card| return card == name));
        if self.is_asked_for || is_wanted(self.key.unwrap_or(self.title.name()))
        {
            state.set_open(true);
        }
        let shown = card_frame(ui).inner_margin(Margin::ZERO).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let gap = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = 0.0;
            if self.head(ui, state.is_open(), state.openness(ui.ctx())).clicked()
            {
                state.toggle(ui);
            }
            let body = state.show_body_unindented(ui, |ui| {
                let margin = Margin { left: 14, right: 14, top: 4, bottom: 14 };
                return egui::Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = vec2(gap.x, 8.0);
                        ui.set_min_width(ui.available_width());
                        return draw(ui);
                    })
                    .inner;
            });
            return body.map(|body| return body.inner);
        });
        if self.is_asked_for
        {
            // It opens step by step, and is not yet as tall as it will be.
            let opened = shown.response.rect.with_max_y(shown.response.rect.top() + FOLD_HEIGHT * 4.0);
            if !ui.clip_rect().y_range().contains(opened.top()) || !ui.clip_rect().y_range().contains(opened.bottom())
            {
                ui.scroll_to_rect(opened, Some(Align::Center));
            }
        }
        return shown.inner;
    }

    fn head(&mut self, ui: &mut egui::Ui, is_open: bool, openness: f32) -> Response
    {
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), FOLD_HEIGHT), Sense::click());
        response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, self.title.name()));
        let colors = colors(ui);
        let is_near = response.hovered() || response.has_focus();
        if is_near
        {
            ui.painter().rect_filled(area.shrink(1.0), CornerRadius::same(theme::CARD_CORNER), theme::mixed(colors.surface, colors.hovered, 0.55));
        }
        if response.has_focus()
        {
            let edge = Stroke::new(1.5_f32, colors.accent);
            ui.painter().rect_stroke(area.shrink(1.0), CornerRadius::same(theme::CARD_CORNER), edge, StrokeKind::Inside);
        }
        let middle = area.center().y;
        let color = self.color.unwrap_or(colors.accent);
        let tile = Rect::from_center_size(pos2(area.left() + TILE_ROOM / 2.0, middle), vec2(TILE_SIDE, TILE_SIDE));
        ui.painter().rect_filled(tile, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, color, 0.16));
        self.icon.paint(ui.painter(), tile.center(), ICON_SIDE, color);
        let mark_at = pos2(area.right() - 20.0, middle);
        paint_fold_mark(ui.painter(), mark_at, openness, if is_near { colors.text } else { colors.muted });
        let words = Rect::from_min_max(pos2(area.left() + TILE_ROOM, area.top()), pos2(area.right() - 40.0, area.bottom()));
        let told = if is_open && self.is_told_inside { "" } else { self.told };
        paint_words(ui, words, [self.title.name(), told], theme::BODY_SIZE);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        return response.titled(self.title.clone().now(self.told));
    }
}

/// One thing of a list: a mark, its name, what is known about it, and its
/// commands at the right.
pub(super) struct ListLine<'a>
{
    pub(super) icon: Icon,
    pub(super) color: Color32,
    pub(super) title: &'a str,
    pub(super) told: &'a str,
    /// It is the one of the list that counts now.
    pub(super) is_chosen: bool,
}

impl ListLine<'_>
{
    /// The command drawn first stands furthest to the right.
    pub(super) fn show(self, ui: &mut egui::Ui, commands: impl FnOnce(&mut egui::Ui)) -> Response
    {
        let ground = ui.painter().add(egui::Shape::Noop);
        let (words, response) = with_commands(ui, LINE_HEIGHT, commands);
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, self.title));
        let colors = colors(ui);
        let is_near = ui.rect_contains_pointer(response.rect);
        if is_near || self.is_chosen
        {
            let fill = if self.is_chosen { theme::mixed(colors.surface, colors.chosen, 0.6) } else { theme::mixed(colors.surface, colors.hovered, 0.5) };
            let around = response.rect.expand2(vec2(8.0, 0.0));
            ui.painter().set(ground, egui::Shape::rect_filled(around, CornerRadius::same(theme::CONTROL_CORNER), fill));
        }
        self.icon.paint(ui.painter(), pos2(words.left() + ICON_SIDE / 2.0 + 2.0, words.center().y), ICON_SIDE, self.color);
        let beside = Rect::from_min_max(pos2(words.left() + 32.0, words.top()), words.max);
        paint_words(ui, beside, [self.title, self.told], theme::BODY_SIZE);
        return response;
    }
}

/// A count with a comma between its groups of three.
pub(super) fn thousands(count: usize) -> String
{
    let figures = count.to_string();
    let mut told = String::new();
    for (place, figure) in figures.chars().enumerate()
    {
        if place > 0 && figures.len().saturating_sub(place).is_multiple_of(3)
        {
            told.push(',');
        }
        told.push(figure);
    }
    return told;
}

/// `1 file` or `1,240 files`: a count with the word that fits it.
pub(super) fn counted(count: usize, one: &str, several: &str) -> String
{
    return if count == 1 { format!("1 {one}") } else { format!("{} {several}", thousands(count)) };
}

/// Something to know now, on a ground of its colour.
pub(super) fn notice(ui: &mut egui::Ui, icon: Icon, color: Color32, text: &str) -> Response
{
    return notice_with(ui, icon, color, |ui| {
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The same around whatever `draw` draws.
pub(super) fn notice_with(ui: &mut egui::Ui, icon: Icon, color: Color32, draw: impl FnOnce(&mut egui::Ui)) -> Response
{
    let colors = colors(ui);
    let frame = egui::Frame::new()
        .fill(theme::mixed(colors.surface, color, 0.12))
        .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, color, 0.45)))
        .corner_radius(CornerRadius::same(theme::CONTROL_CORNER))
        .inner_margin(Margin::symmetric(11, 8));
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
            icon.show(ui, ICON_SIDE, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                draw(ui);
            });
        });
    });
    return shown.response;
}

/// Something the user wrote down that can be taken away again. Says whether that
/// was asked for.
pub(super) fn kept_line(ui: &mut egui::Ui, text: &str, warning: Option<[&str; 2]>) -> bool
{
    let mut is_removed = false;
    let colors = colors(ui);
    let frame = egui::Frame::new().fill(colors.sunken).corner_radius(CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(Margin::symmetric(10, 2));
    frame.show(ui, |ui| {
        let line = vec2(ui.available_width(), ICON_BUTTON_SIDE);
        ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
            is_removed = icon_button(ui, Icon::Remove, hints::window::REMOVE_LINE.named("Remove").now(text)).clicked();
            if let Some([word, reason]) = warning
            {
                badge(ui, word, colors.warning).explained(Said::from(word).refused(reason));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace()).truncate());
            });
        });
    });
    return is_removed;
}

/// A menu to choose one thing from, with the chevron of the other controls.
pub(super) fn picker(id: impl std::hash::Hash) -> egui::ComboBox
{
    return egui::ComboBox::from_id_salt(id).icon(|ui, area, visuals, _, _| {
        paint_fold_mark(ui.painter(), area.center(), 1.0, visuals.fg_stroke.color);
    });
}

/// A list that shows its first lines, and all of them once somebody asks. A
/// list that scrolls inside a page that scrolls would catch the wheel.
pub(super) struct LongList
{
    id: egui::Id,
    count: usize,
    first: usize,
}

impl LongList
{
    pub(super) fn new(ui: &egui::Ui, key: &str, [count, first]: [usize; 2]) -> Self
    {
        return Self { id: ui.make_persistent_id(("long_list", key)), count, first };
    }

    fn is_whole(&self, ui: &egui::Ui) -> bool
    {
        return ui.data(|data| return data.get_temp(self.id).unwrap_or(false));
    }

    /// How many lines to draw.
    pub(super) fn shown(&self, ui: &egui::Ui) -> usize
    {
        return if self.is_whole(ui) { self.count } else { self.count.min(self.first) };
    }

    /// The way to the other lines, when there are any.
    pub(super) fn more_button(&self, ui: &mut egui::Ui)
    {
        if self.count <= self.first
        {
            return;
        }
        let is_whole = self.is_whole(ui);
        let (icon, text) = if is_whole { (Icon::ChevronUp, "Show fewer".to_string()) } else { (Icon::ChevronDown, format!("Show all {}", self.count)) };
        if labeled_button(ui, icon, &text, Weight::Plain).explained(hints::window::SHOW_MORE.named(&text)).clicked()
        {
            ui.data_mut(|data| data.insert_temp(self.id, !is_whole));
        }
    }
}

/// A figure on a tile of its own.
pub(super) struct Figure<'a>
{
    pub(super) name: Said<'a>,
    pub(super) value: String,
    /// For a figure that wants to be looked at.
    pub(super) color: Option<Color32>,
}

impl<'a> Figure<'a>
{
    pub(super) fn new(name: impl Into<Said<'a>>, value: impl std::fmt::Display) -> Self
    {
        return Self { name: name.into(), value: value.to_string(), color: None };
    }

    /// Give it `color` while `is_wanted`.
    pub(super) fn colored_if(mut self, is_wanted: bool, color: Color32) -> Self
    {
        self.color = is_wanted.then_some(color);
        return self;
    }
}

/// How many tiles stand beside each other in `width`, for `count` of them.
fn figures_in_a_line(width: f32, count: usize) -> usize
{
    let fitting = ((width + FIGURE_GAP) / (FIGURE_LEAST_WIDTH + FIGURE_GAP)).floor().max(1.0) as usize;
    if fitting >= count
    {
        return count.max(1);
    }
    // Full lines look better than one tile left over on a line of its own.
    return (1..=fitting).rev().find(|line| return count.checked_rem(*line) == Some(0) && line.saturating_mul(2) > fitting).unwrap_or(fitting);
}

/// Tiles of one width that fill the line.
pub(super) fn figure_tiles(ui: &mut egui::Ui, figures: &[Figure<'_>])
{
    let width = ui.available_width();
    let in_line = figures_in_a_line(width, figures.len());
    let gaps = FIGURE_GAP * in_line.saturating_sub(1) as f32;
    let tile_width = (width - gaps) / in_line as f32;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(FIGURE_GAP, FIGURE_GAP);
        for line in figures.chunks(in_line)
        {
            ui.horizontal(|ui| {
                for figure in line
                {
                    figure_tile(ui, figure, tile_width);
                }
            });
        }
    });
}

fn figure_tile(ui: &mut egui::Ui, figure: &Figure<'_>, width: f32)
{
    let (area, response) = ui.allocate_exact_size(vec2(width, FIGURE_HEIGHT), Sense::hover());
    let spoken = format!("{}: {}", figure.name.name(), figure.value);
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &spoken));
    let colors = colors(ui);
    ui.painter().rect(area, CornerRadius::same(theme::CARD_CORNER), colors.surface, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
    let words = Rect::from_min_max(pos2(area.left() + 12.0, area.top()), pos2(area.right() - 10.0, area.bottom()));
    let name = cut(ui, figure.name.name(), egui::FontId::proportional(theme::SMALL_SIZE), colors.muted, words.width());
    let ink = figure.color.unwrap_or(colors.text);
    let value = cut(ui, &figure.value, theme::strong_font(ui.style(), theme::TITLE_SIZE), ink, words.width());
    let top = words.center().y - (name.size().y + value.size().y) / 2.0;
    let below = top + name.size().y;
    ui.painter().galley(pos2(words.left(), top), name, colors.muted);
    ui.painter().galley(pos2(words.left(), below), value, ink);
    response.titled(figure.name.clone());
}

/// A line of `height` with commands at its right end. Gives the room that is
/// left for words, and the whole line.
fn with_commands(ui: &mut egui::Ui, height: f32, commands: impl FnOnce(&mut egui::Ui)) -> (Rect, Response)
{
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    // A part of its own: the line is as tall as asked, whatever stands in it.
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(Layout::right_to_left(Align::Center)));
    right.spacing_mut().item_spacing.x = 6.0;
    commands(&mut right);
    let end = (right.min_rect().left() - 12.0).clamp(area.left(), area.right());
    return (Rect::from_min_max(area.min, pos2(end, area.bottom())), response);
}

/// A title of `size` with the smaller words about it below, in the middle of
/// the height of `area`.
fn paint_words(ui: &egui::Ui, area: Rect, [title, told]: [&str; 2], size: f32)
{
    let colors = colors(ui);
    let title = cut(ui, title, theme::strong_font(ui.style(), size), colors.text, area.width());
    if told.is_empty()
    {
        let top = area.center().y - title.size().y / 2.0;
        ui.painter().galley(pos2(area.left(), top), title, colors.text);
        return;
    }
    let told = cut(ui, told, egui::FontId::proportional(theme::SMALL_SIZE), colors.muted, area.width());
    let top = area.center().y - (title.size().y + told.size().y) / 2.0;
    let below = top + title.size().y;
    ui.painter().galley(pos2(area.left(), top), title, colors.text);
    ui.painter().galley(pos2(area.left(), below), told, colors.muted);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn drawn(draw: impl FnMut(&mut egui::Ui))
    {
        let mut draw = draw;
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| draw(ui));
        });
    }

    #[test]
    fn tiles_fill_their_lines()
    {
        assert_eq!(figures_in_a_line(1200.0, 4), 4, "all of them fit");
        assert_eq!(figures_in_a_line(700.0, 8), 4, "two full lines, not five and three");
        assert_eq!(figures_in_a_line(700.0, 11), 5, "no even split: as many as fit");
        assert_eq!(figures_in_a_line(40.0, 3), 1);
        assert_eq!(figures_in_a_line(400.0, 0), 1, "never a division by nothing");
    }

    #[test]
    fn commands_keep_to_the_right_and_leave_the_rest_to_the_words()
    {
        drawn(|ui| {
            let (words, line) = with_commands(ui, 40.0, |ui| {
                ui.allocate_exact_size(vec2(90.0, 20.0), Sense::hover());
            });
            assert!((line.rect.right() - words.right() - 102.0).abs() < 1.0, "{words:?} in {:?}", line.rect);
            assert!((line.rect.height() - 40.0).abs() < 0.1);
            let gap = ui.spacing().item_spacing.y;
            assert!((ui.cursor().top() - line.rect.bottom() - gap).abs() < 0.1, "what comes next lies below the line");
        });
    }

    #[test]
    fn a_head_without_commands_keeps_its_height()
    {
        drawn(|ui| {
            let top = ui.cursor().top();
            page_head(ui, "Play", "How it is launched", |_| {});
            assert!(ui.cursor().top() - top >= HEAD_HEIGHT);
        });
    }

    #[test]
    fn a_long_count_is_told_in_groups_of_three()
    {
        for (count, told) in [(0, "0"), (999, "999"), (1000, "1,000"), (45_541, "45,541"), (1_234_567, "1,234,567")]
        {
            assert_eq!(thousands(count), told);
        }
    }

    #[test]
    fn a_folded_card_does_not_draw_what_it_holds()
    {
        drawn(|ui| {
            let mut is_drawn = false;
            assert!(fold_card(Icon::Health, "Trash", "Nothing in it").show(ui, |_| is_drawn = true).is_none());
            assert!(!is_drawn, "reading a disk for a card nobody opened would cost every frame");
        });
    }
}
