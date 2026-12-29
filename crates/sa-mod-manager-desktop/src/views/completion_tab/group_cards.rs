//! The groups of the checklist as cards beside each other. An open one has its
//! items on a plate below its row, so no card moves when it is opened.

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, Vec2, pos2, vec2};
use super::card_sections::Opening;
use super::listing::{EXTRA_CONTENT, EXTRA_SHORT, ItemGroup};
use super::sections::When;
use super::super::cards::CARD_GAP;
use super::super::compact_text::{Piece, as_sentence, line_of_pieces};
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, hint_below, title_of_card};
use super::super::hints;
use super::super::icons::Icon;
use super::super::motion::{GROWING, gliding};
use super::super::progress_marks::{paint_bar, paint_tile, share_of, whole_percent};
use super::super::state_marks::CategoryLook;
use super::super::super::theme::{self, colors};

pub(super) const CARD_HEIGHT: f32 = 78.0;
const PADDING: f32 = 13.0;
const TILE_SIDE: f32 = 36.0;

/// A card of something that waits: without a bar, and with a smaller tile.
const LOW_HEIGHT: f32 = 54.0;
const LOW_TILE: f32 = 30.0;
const CARD_BAR: f32 = 5.0;

/// The tile before the name of a list that has no card.
const LIST_TILE: f32 = 28.0;

/// The small tiles of the kinds in a group of several, as shares of the tile they
/// stand on: how wide one is, and the room between two of them.
const KIND_SIDE: f32 = 0.4;
const KIND_GAP: f32 = 0.07;
/// More of them do not fit on the tile. The words that come up name them all.
const MOST_KINDS: usize = 4;
const KIND_LINE: f32 = 18.0;
/// Between what is left, what can be done now and what ends.
const WORDS_GAP: f32 = 9.0;

/// The narrowest card whose name and figures still read well. Two of them stand
/// beside each other in the smallest window.
const LEAST_CARD: f32 = 270.0;

/// The sizes of a card's name: a long one on a narrow card is written smaller
/// before any of it is left out.
const NAME_SIZES: [f32; 3] = [theme::BODY_SIZE, theme::BODY_SIZE - 1.0, theme::BODY_SIZE - 2.0];

/// A card is not made wider than this to have its name in full.
const MOST_CARD: f32 = 420.0;

/// From this width on, a card has room for its share in per cent.
const WITH_PERCENT: f32 = 330.0;

/// The sign on the tile of a group.
#[derive(Clone)]
pub(super) enum GroupSign<'a>
{
    /// One category, and when what is left of it can be done.
    Category(CategoryLook<'a>, When),
    /// The list of the nearest items.
    Icon(Icon),
    /// What is left in a district, a part of the story or for a person: each
    /// kind with its name and how many there are, the most first.
    Kinds(Vec<KindLeft<'a>>),
    /// The game's own icon of the one who gives the items, when what is left can be
    /// done, and what that is.
    Person(CategoryLook<'a>, When, Vec<KindLeft<'a>>),
}

#[derive(Clone, Copy)]
pub(super) struct KindLeft<'a>
{
    pub(super) look: CategoryLook<'a>,
    pub(super) name: &'a str,
    pub(super) left: usize,
    pub(super) now: usize,
    pub(super) is_later: bool,
}

impl KindLeft<'_>
{
    /// Bright where something can be done now, and hollow where all of it waits.
    fn paint_tile(&self, ui: &egui::Ui, area: Rect)
    {
        if self.is_later
        {
            self.look.paint_later_tile(ui, area);
        }
        else
        {
            self.look.paint_tile(ui.painter(), area);
        }
    }
}

/// The tile of a category as its marks on the map are: bright where something can
/// be done now or nothing is said, hollow where all of it waits, green when complete.
pub(super) fn paint_category(ui: &egui::Ui, area: Rect, look: CategoryLook<'_>, when: When)
{
    match when
    {
        When::Now | When::Unsaid => look.paint_tile(ui.painter(), area),
        When::Later | When::Missed => look.paint_later_tile(ui, area),
        When::Done => look.paint_done_tile(ui, area),
    }
}

/// Where the small tiles of so many kinds stand on the tile: beside each other,
/// and from three on in two rows.
fn places_of_kinds(tile: Rect, count: usize) -> Vec<Rect>
{
    let side = tile.height() * KIND_SIDE;
    let step = side + tile.height() * KIND_GAP;
    let rows = if count > 2 { 2.0 } else { 1.0 };
    let half = vec2((step + side) * 0.5, (step * (rows - 1.0) + side) * 0.5);
    let first = pos2(tile.center().x - half.x, tile.center().y - half.y);
    let cells = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0_f32]];
    let place = |[column, row]: [f32; 2]| {
        return Rect::from_min_size(pos2(first.x + step * column, first.y + step * row), Vec2::splat(side));
    };
    return cells.into_iter().take(count.min(MOST_KINDS)).map(place).collect();
}

pub(super) fn paint_sign(ui: &egui::Ui, tile: Rect, sign: &GroupSign<'_>)
{
    let (painter, colors) = (ui.painter(), colors(ui));
    let icon_side = tile.height() * 0.55;
    match sign
    {
        GroupSign::Category(look, when) | GroupSign::Person(look, when, _) => paint_category(ui, tile, *look, *when),
        GroupSign::Icon(icon) =>
        {
            paint_tile(painter, tile, colors.chosen);
            icon.paint(painter, tile.center(), icon_side, colors.accent);
        }
        GroupSign::Kinds(kinds) => match kinds.as_slice()
        {
            [] =>
            {
                paint_tile(painter, tile, theme::mixed(colors.surface, colors.done, 0.22));
                Icon::Check.paint(painter, tile.center(), icon_side, colors.done);
            }
            [only] => only.paint_tile(ui, tile),
            several =>
            {
                paint_tile(painter, tile, theme::mixed(colors.surface, colors.text, 0.09));
                for (kind, place) in several.iter().zip(places_of_kinds(tile, several.len()))
                {
                    kind.paint_tile(ui, place);
                }
            }
        },
    }
}

/// The tile before the name of a list that has no card to show it.
pub(super) fn list_tile(ui: &mut egui::Ui, sign: &GroupSign<'_>)
{
    let (tile, response) = ui.allocate_exact_size(Vec2::splat(LIST_TILE), egui::Sense::hover());
    paint_sign(ui, tile, sign);
    response.explained(hints::completion::GROUP_SIGN.now(sign_in_words(sign)));
}

/// What the looks of a sign say; nothing of one that never changes.
fn sign_in_words(sign: &GroupSign<'_>) -> &'static str
{
    let look = |when: When| {
        return match when
        {
            When::Now => "Bright, as something can be done now",
            When::Unsaid => "Bright, as nothing says that it has to wait",
            When::Later => "Hollow, as all that is left has to wait",
            When::Missed => "Hollow, as what is left can no longer be done",
            When::Done => "Green, as all of it is done",
        };
    };
    return match sign
    {
        GroupSign::Category(_, when) | GroupSign::Person(_, when, _) => look(*when),
        GroupSign::Icon(_) => "",
        GroupSign::Kinds(kinds) => match kinds.as_slice()
        {
            [] => "A green tick, as nothing is left here",
            [only] if only.is_later => look(When::Later),
            [_] => "The one kind of thing that is left here",
            _ => "A small sign for each kind of thing that is left, hollow where it has to wait",
        },
    };
}

/// The kinds of a group by their names, for the words that come up over it.
fn kinds_in_words(ui: &mut egui::Ui, kinds: &[KindLeft<'_>])
{
    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
    for kind in kinds
    {
        ui.horizontal(|ui| {
            let (tile, _) = ui.allocate_exact_size(Vec2::splat(KIND_LINE), egui::Sense::hover());
            kind.paint_tile(ui, tile);
            ui.label(theme::strong(ui, kind.left.to_string(), theme::BODY_SIZE));
            ui.label(kind.name);
            if kind.now > 0
            {
                let now = format!("{} now", kind.now);
                ui.label(theme::strong(ui, now, theme::SMALL_SIZE).color(theme::ink(ui, colors(ui).accent)));
            }
        });
    }
}

/// How many columns of at least `least` fit `width`, with a gap between them,
/// and how wide each is then.
pub(super) fn columns_in(width: f32, least: f32, gap: f32) -> (usize, f32)
{
    // cast: allow the column count is a handful, and a negative width gives none
    let count = ((width + gap) / (least + gap)).floor().max(1.0) as u16;
    let taken = gap * (f32::from(count) - 1.0);
    return (usize::from(count), ((width - taken) / f32::from(count)).max(0.0));
}

/// The columns of so many cards, and the width of one. Where the page is high
/// enough for all of them, there are fewer in a row and each has more room.
pub(super) fn card_columns(room: Vec2, cards: usize) -> (usize, f32)
{
    let (mut columns, mut width) = columns_in(room.x, LEAST_CARD, CARD_GAP);
    while let Some(fewer) = columns.checked_sub(1).filter(|fewer| return *fewer > 0)
    {
        // cast: allow the counts of columns and rows are a handful
        let (across, rows) = (fewer as f32, cards.div_ceil(fewer) as f32);
        let wider = (room.x - CARD_GAP * (across - 1.0)) / across;
        if wider > MOST_CARD || rows * (CARD_HEIGHT + CARD_GAP) > room.y
        {
            break;
        }
        (columns, width) = (fewer, wider);
    }
    return (columns, width);
}

/// The star at the corner of a tile, how much of a small tile it may take, and how
/// near to it a click still counts.
const STAR_BADGE: f32 = 17.0;
const STAR_SHARE: f32 = 0.54;
const STAR_REACH: f32 = 26.0;
/// What the star is called below the card it stands on.
const STAR: &str = "goal";

/// What a click on a card asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardClick
{
    Toggle,
    /// To make it a goal, or no longer.
    Goal,
}

/// The star of a goal at the corner of its tile. Without a goal it is there while
/// the pointer is on the card. Returns whether it was clicked.
pub(in super::super) fn goal_star(ui: &egui::Ui, card: &egui::Response, tile: Rect, is_goal: bool) -> bool
{
    let is_near = ui.rect_contains_pointer(card.rect) || card.has_focus();
    if !is_goal && !is_near
    {
        return false;
    }
    let at = pos2(tile.left() + 1.0, tile.top() + 1.0);
    let badge = STAR_BADGE.min(tile.width() * STAR_SHARE);
    let reach = Rect::from_center_size(at, Vec2::splat(STAR_REACH)).intersect(card.rect);
    let star = ui.interact(reach, card.id.with(STAR), egui::Sense::click());
    let words = if is_goal { "No longer a goal" } else { "Make it a goal" };
    star.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, is_goal, words));
    let (painter, colors) = (ui.painter(), colors(ui));
    let is_pointed = star.hovered() || star.has_focus();
    let (ground, ink) = match (is_goal, is_pointed)
    {
        (true, _) => (colors.accent, colors.on_accent),
        (false, true) => (colors.chosen, colors.accent),
        (false, false) => (colors.pressed, colors.text),
    };
    // The ring keeps it apart from a tile of any colour.
    painter.circle_filled(at, badge / 2.0 + 2.0, if is_near { colors.hovered } else { colors.surface });
    painter.circle_filled(at, badge / 2.0, ground);
    let icon = if is_goal { Icon::StarFilled } else { Icon::Star };
    icon.paint(painter, at, badge * 0.68, ink);
    let star = star.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::completion::GOAL.named(words));
    return star.clicked();
}

/// What stands in the corner of a card, by which the cards are put in order or compared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CardFigure
{
    /// The way to the nearest of its items.
    Distance(String),
    /// What is left of it adds to the game's own percentage.
    Worth(String),
}

/// How a card stands among the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CardState
{
    /// What the cards stand by, where its words do not say that: how far its nearest
    /// item is, or what it still adds to the game's percentage.
    pub(super) figure: Option<CardFigure>,
    pub(super) is_open: bool,
    /// The heading over the cards says that they are extra content.
    pub(super) is_extra_told: bool,
    /// It waits below others that can be done, and takes less room.
    pub(super) is_low: bool,
    /// The heading over the cards says what they wait for.
    pub(super) is_opening_told: bool,
}

/// What there is in a group: `Pigeons 3`, `Stunt jumps`.
fn kinds_beside(kinds: &[KindLeft<'_>], font: &egui::FontId, ink: Color32) -> Vec<Piece>
{
    let words = kinds.iter().map(|kind| return if kind.left > 1 { format!("{} {}", kind.name, kind.left) } else { kind.name.to_string() });
    return words.map(|words| return Piece::new(words, font, ink)).collect();
}

/// The card of a group under the pointer: every figure of it in words, and below them what
/// there is to say about all of these cards.
fn about_group(ui: &mut egui::Ui, group: &ItemGroup, sign: &GroupSign<'_>, opening: Option<&Opening>, figure: Option<&CardFigure>)
{
    let ink = colors(ui).text;
    title_of_card(ui, &group.name);
    let now = match group.open.now
    {
        0 => group.open.now_in_words().map(|_| return "Nothing of it can be done at this point of the story".to_string()),
        now if let Some(mission) = group.taken_back_by() => Some(format!("{now} can be done, but “{mission}” takes them back. Wait until after it")),
        now => Some(format!("{now} can be done at this point of the story")),
    };
    let opens = opening.map(|opening| return match &opening.missions
    {
        Some(missions) => format!("The first of them after {missions}"),
        None => as_sentence(&opening.hint),
    });
    let nearest = figure.and_then(|figure| return match figure
    {
        CardFigure::Distance(words) => Some(format!("The nearest of them is {words} away")),
        CardFigure::Worth(_) => None,
    });
    let worth = match &group.gain
    {
        Some(gain) => Some(as_sentence(&gain.in_words())),
        None => group.worth_in_figures().map(|worth| return format!("What is left there: {worth} of the game's own percentage")),
    };
    let known = [
        ("Done", Some(format!("{} of {}, {:.2}%", group.done, group.total, group.percent))),
        ("Left", Some(as_sentence(&group.left))),
        ("Now", now),
        ("Ends", group.open.ending_in_words().map(|ending| return format!("{ending} for good later in the story"))),
        ("Opens", opens),
        ("Distance", nearest),
        ("Worth", worth),
        ("Counts", group.is_extra.then(|| return "No, the game's own 100% does not need it".to_string())),
        ("Goal", group.is_goal.then(|| return "Yes, the star on it takes it back".to_string())),
        ("Sign", Some(sign_in_words(sign).to_string())),
    ];
    for (label, words) in known
    {
        if let Some(words) = words.filter(|words| return !words.is_empty())
        {
            row(ui, label, |ui| value(ui, &words, ink));
        }
    }
    if let GroupSign::Kinds(kinds) | GroupSign::Person(_, _, kinds) = sign && !kinds.is_empty()
    {
        ui.add_space(4.0);
        ui.scope(|ui| kinds_in_words(ui, kinds));
    }
    hint_below(ui, &hints::completion::GROUP_CARD);
}

/// One group, and what a click on it asks for.
pub(super) fn group_card(ui: &mut egui::Ui, width: f32, group: &ItemGroup, sign: &GroupSign<'_>, state: CardState) -> Option<CardClick>
{
    let CardState { figure, is_open, is_extra_told, is_low, is_opening_told } = state;
    let (height, tile_side) = if is_low { (LOW_HEIGHT, LOW_TILE) } else { (CARD_HEIGHT, TILE_SIDE) };
    let (card, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, &group.name);
    });
    if !ui.is_rect_visible(card)
    {
        return response.clicked().then_some(CardClick::Toggle);
    }
    let colors = colors(ui);
    // The pointer is on the card also where it is on the star.
    let is_near = response.hovered() || response.has_focus() || (group.category.is_some() && ui.rect_contains_pointer(card));
    let is_complete = group.is_complete();
    let near = ui.ctx().animate_bool(response.id.with("near"), is_near);
    let opened = ui.ctx().animate_bool(response.id.with("opened"), is_open);
    let fill = theme::mixed(colors.surface, colors.hovered, near);
    let edge = Stroke::new(1.0 + 0.5 * opened, theme::mixed(theme::mixed(colors.line, colors.faint, near), colors.accent, opened));
    let painter = ui.painter().clone();
    painter.rect(card, CornerRadius::same(theme::CARD_CORNER), fill, edge, egui::StrokeKind::Inside);

    // The middle of the tile is that of the two lines, on a low card as on any other.
    let above = if is_low { (LOW_HEIGHT - LOW_TILE) / 2.0 } else { PADDING };
    let tile = Rect::from_min_size(pos2(card.left() + PADDING, card.top() + above), Vec2::splat(tile_side));
    paint_sign(ui, tile, sign);
    let is_star_clicked = group.category.is_some() && goal_star(ui, &response, tile, group.is_goal);

    let first_line = tile.center().y - 9.0;
    let second_line = first_line + if is_low { 19.0 } else { 20.0 };
    let arrow = pos2(card.right() - PADDING - 5.0, first_line);
    super::super::cards::paint_flip_mark(&painter, arrow, opened, theme::mixed(colors.faint, colors.accent, opened));
    let (mut name_right, right) = (arrow.x - 13.0, card.right() - PADDING);
    let line = |text: &str, font: egui::FontId, color: Color32, room: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        return ui.fonts(|fonts| return fonts.layout_job(job));
    };
    let ink = if is_complete { colors.done } else { colors.text };
    let small = egui::FontId::proportional(theme::SMALL_SIZE);
    let count = line(&format!("{} / {}", group.done, group.total), theme::strong_font(ui.style(), theme::BODY_SIZE), ink, 120.0);
    if let Some(figure) = &figure
    {
        let (words, ink) = match figure
        {
            CardFigure::Distance(words) => (words, colors.muted),
            // Green is what is done, and this is still to be won.
            CardFigure::Worth(words) => (words, colors.muted),
        };
        let figure = line(words, small.clone(), ink, 70.0);
        name_right -= figure.size().x;
        painter.galley(pos2(name_right, first_line - figure.size().y / 2.0), figure, ink);
        name_right -= 10.0;
    }
    // The name has its line for itself, so that it is seen whole on a narrow card.
    let left = tile.right() + 11.0;
    let written = |size: f32| return line(&group.name, theme::strong_font(ui.style(), size), colors.text, name_right - left);
    let whole = NAME_SIZES.into_iter().map(written).find(|name| return !name.elided);
    let name = whole.unwrap_or_else(|| return written(theme::BODY_SIZE));
    let mut words_right = right - count.size().x;
    painter.galley(pos2(words_right, second_line - count.size().y / 2.0), count, ink);
    let opening = Opening::of(group);
    // Of a group that is not begun, the count has said it. Of one that waits, how far off
    // it is matters more, and takes this room.
    if width >= WITH_PERCENT && group.done > 0 && opening.is_none()
    {
        let percent = line(&whole_percent(group.percent), small.clone(), if is_complete { colors.done } else { colors.muted }, 60.0);
        words_right -= percent.size().x + 10.0;
        painter.galley(pos2(words_right, second_line - percent.size().y / 2.0), percent, colors.muted);
    }
    let strong = theme::strong_font(ui.style(), theme::SMALL_SIZE);
    // How much the game itself asks for is said after what can be done.
    let (left_over, asked_for) = match group.left.split_once(", ")
    {
        Some((left_over, asked_for)) => (left_over, Some(asked_for)),
        None => (group.left.as_str(), None),
    };
    let mut pieces = match &opening
    {
        // What waits there is all that the heading does not say.
        Some(_) if is_opening_told => match sign
        {
            GroupSign::Kinds(kinds) | GroupSign::Person(_, _, kinds) => kinds_beside(kinds, &small, colors.muted),
            GroupSign::Category(..) | GroupSign::Icon(_) => Vec::new(),
        },
        // The count beside it tells how many are left; what they wait for is news.
        Some(opening) =>
        {
            let hint = Piece::new(&opening.hint, &small, colors.muted);
            let hint = match opening.hint_without_giver()
            {
                Some(short) => hint.or_shorter(short),
                None => hint,
            };
            let distance = opening.distance.as_ref().map(|distance| {
                return Piece::new(distance, &small, colors.faint).or_shorter(format!("{} away", opening.away));
            });
            std::iter::once(hint).chain(distance).collect()
        }
        None => vec![Piece::new(left_over, &small, colors.muted)],
    };
    pieces.extend(group.open.now_in_words().filter(|_| return opening.is_none()).map(|now| match group.open.now
    {
        0 => return Piece::new(now, &small, theme::mixed(colors.muted, colors.faint, 0.6)),
        _ if let Some(mission) = group.taken_back_by() => return Piece::new(format!("better after “{mission}”"), &small, colors.muted).or_shorter(now),
        _ if group.open.is_in_vain() => return Piece::new(now, &small, colors.muted),
        // Where something waits to be done, the eye finds it first.
        _ => return Piece::new(now, &strong, theme::ink(ui, colors.accent)),
    }));
    pieces.extend(group.open.ending_in_words().map(|ending| return Piece::new(ending, &strong, theme::ink(ui, colors.warning))));
    pieces.extend(asked_for.map(|words| return Piece::new(words, &small, colors.faint)));
    pieces.extend((group.is_extra && !is_extra_told).then(|| return Piece::new(EXTRA_CONTENT, &small, colors.faint).or_shorter(EXTRA_SHORT)));
    let words = ui.fonts(|fonts| {
        let line = line_of_pieces(fonts, words_right - 10.0 - left, WORDS_GAP, &pieces);
        return fonts.layout_job(line);
    });
    painter.galley(pos2(left, first_line - name.size().y / 2.0), name, colors.text);
    painter.galley(pos2(left, second_line - words.size().y / 2.0), words, colors.muted);

    let bar = Rect::from_min_max(
        pos2(card.left() + PADDING, card.bottom() - PADDING - CARD_BAR),
        pos2(card.right() - PADDING, card.bottom() - PADDING),
    );
    if !is_low
    {
        // Another save, or something that was just done, is seen as a movement.
        let share = gliding(ui.ctx(), egui::Id::new(("group_share", group.key.as_str())), share_of(group.done, group.total), GROWING);
        paint_bar(&painter, bar, share, [colors.done, theme::mixed(colors.line, colors.pressed, near)]);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // The star has words of its own, which those of the card would keep away.
    let is_on_star = ui.ctx().read_response(response.id.with(STAR)).is_some_and(|star| return star.hovered());
    let response = if is_on_star { response } else { response.explained_by(|ui| about_group(ui, group, sign, opening.as_ref(), figure.as_ref())) };
    return match (is_star_clicked, response.clicked())
    {
        (true, _) => Some(CardClick::Goal),
        (false, true) => Some(CardClick::Toggle),
        (false, false) => None,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::listing::{ListingRequest, listed_groups};
    use super::super::super::super::window::{ChecklistFilter, ChecklistGrouping, fixture_checklist};
    use crate::capabilities::progress::ManualMarks;

    #[test]
    fn columns_follow_the_width_and_never_vanish()
    {
        assert_eq!(columns_in(0.0, 300.0, 10.0).0, 1);
        assert_eq!(columns_in(609.0, 300.0, 10.0).0, 1);
        let (count, width) = columns_in(610.0, 300.0, 10.0);
        assert_eq!(count, 2);
        assert!((width - 300.0).abs() < 0.01);
        let (count, width) = columns_in(1000.0, 300.0, 10.0);
        assert_eq!(count, 3);
        assert!((width * 3.0 + 20.0 - 1000.0).abs() < 0.01, "the cards fill the row");
    }

    #[test]
    fn the_kinds_of_a_group_stay_on_its_tile_and_apart()
    {
        let tiles = [TILE_SIDE, LIST_TILE].map(|side| return Rect::from_min_size(pos2(20.0, 30.0), Vec2::splat(side)));
        for (tile, count) in tiles.into_iter().flat_map(|tile| return (2..=7).map(move |count| return (tile, count)))
        {
            let places = places_of_kinds(tile, count);
            assert_eq!(places.len(), count.min(MOST_KINDS));
            assert!(places.iter().all(|place| return tile.contains_rect(*place)), "{count} kinds");
            for (index, place) in places.iter().enumerate()
            {
                assert!(places.iter().skip(index + 1).all(|other| return !place.intersects(*other)), "{count} kinds");
            }
        }
    }

    #[test]
    fn a_click_on_the_star_makes_a_goal_and_one_beside_it_opens_the_card()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let request = ListingRequest { grouping: ChecklistGrouping::Category, filter: ChecklistFilter::All, counted_only: false, region: None, character: None, search: "" };
        let mut group = listed_groups(&checklist, &request).into_iter().next().expect("the fixture has categories");
        let clicked = |group: &ItemGroup, at: egui::Pos2| {
            let context = egui::Context::default();
            let frame = |events: Vec<egui::Event>| {
                let mut clicked = None;
                let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
                    egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                        let state = CardState { figure: None, is_open: false, is_extra_told: false, is_low: false, is_opening_told: false };
                        clicked = group_card(ui, 400.0, group, &GroupSign::Icon(Icon::Flag), state);
                    });
                });
                return clicked;
            };
            let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            // The star is there once the pointer is on the card.
            frame(vec![egui::Event::PointerMoved(at)]);
            frame(vec![egui::Event::PointerMoved(at)]);
            frame(vec![button(true)]);
            return frame(vec![button(false)]);
        };
        let (star, name) = (pos2(PADDING + 1.0, PADDING + 1.0), pos2(200.0, 40.0));
        assert_eq!(clicked(&group, star), Some(CardClick::Goal));
        assert_eq!(clicked(&group, name), Some(CardClick::Toggle));
        group.is_goal = true;
        assert_eq!(clicked(&group, star), Some(CardClick::Goal), "the same star takes it back");
        group.category = None;
        assert_eq!(clicked(&group, star), Some(CardClick::Toggle), "only a category is a goal");
    }

    #[test]
    fn a_high_page_has_wider_cards_in_more_rows()
    {
        let columns = |height: f32| return card_columns(vec2(1626.0, height), 26).0;
        assert_eq!(columns(1180.0), 4, "seven rows of four fit");
        assert_eq!(columns(560.0), 5, "six rows of five are less to scroll");
        let (count, width) = card_columns(vec2(1626.0, 5000.0), 4);
        assert!(count == 4 && width <= MOST_CARD, "a card grows no wider than it needs");
        assert_eq!(card_columns(vec2(200.0, 100.0), 0).0, 1);
        assert_eq!(card_columns(vec2(587.0, 420.0), 23).0, 2, "the smallest window has two beside each other");
    }
}
