//! How done, missing and unknown items look in the checklist and on the map,
//! and the colour, the symbol and the shape that tell categories apart.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::super::theme::{self, colors};
use super::super::window::GameIcon;
use sa_mod_manager_phone_map::content::Sign;
use super::hint::Hint;
use super::hints;
use super::icons::Icon;
use super::progress_marks::{INK, paint_bar, paint_sign, paint_tile};
use crate::capabilities::progress::{Availability, ItemStanding, Urgency};
use crate::capabilities::world_map::{MapMarker, MarkerState};

const DONE: Color32 = Color32::from_rgb(52, 178, 120);
const MISSING: Color32 = Color32::from_rgb(240, 129, 63);
const UNKNOWN: Color32 = Color32::from_rgb(140, 150, 166);
const ENDS_NEXT: Color32 = Color32::from_rgb(255, 204, 64);
const ENDS_SOON: Color32 = Color32::from_rgb(232, 184, 74);
const ENDS_LATER: Color32 = Color32::from_rgb(196, 168, 108);
const MISSED: Color32 = Color32::from_rgb(222, 98, 108);
/// What comes later in the story, on the map.
const COMES_LATER: Color32 = Color32::from_rgb(128, 137, 152);

/// The room one mark takes in a line of text.
const MARK_CELL: f32 = 18.0;

/// Half a mark's size in a list.
const LIST_MARK: f32 = 5.0;

/// The colours of the categories, in the order of the checklist. Neighbours
/// differ in hue, and dark signs can be read on all of them.
const CATEGORY_COLORS: [Color32; 12] = [
    Color32::from_rgb(98, 164, 255),
    Color32::from_rgb(255, 148, 106),
    Color32::from_rgb(74, 211, 170),
    Color32::from_rgb(247, 201, 86),
    Color32::from_rgb(190, 154, 255),
    Color32::from_rgb(255, 128, 158),
    Color32::from_rgb(102, 206, 245),
    Color32::from_rgb(176, 217, 104),
    Color32::from_rgb(236, 151, 229),
    Color32::from_rgb(255, 172, 84),
    Color32::from_rgb(146, 160, 255),
    Color32::from_rgb(94, 216, 222),
];

/// The colours of the next twelve. Each is told apart from all of the first and of
/// its own, and none looks like the colours of done, missed or closed.
const LATER_CATEGORY_COLORS: [Color32; 12] = [
    Color32::from_rgb(148, 135, 57),
    Color32::from_rgb(63, 140, 158),
    Color32::from_rgb(207, 72, 171),
    Color32::from_rgb(180, 127, 162),
    Color32::from_rgb(169, 100, 235),
    Color32::from_rgb(184, 163, 105),
    Color32::from_rgb(136, 175, 42),
    Color32::from_rgb(9, 178, 199),
    Color32::from_rgb(196, 196, 253),
    Color32::from_rgb(250, 182, 186),
    Color32::from_rgb(122, 119, 186),
    Color32::from_rgb(207, 99, 13),
];

/// How much duller the first colours are when they are used again.
const ROUND_SHADES: [f32; 2] = [0.2, 0.38];

const ROUND_SHADE: Color32 = Color32::from_rgb(60, 66, 78);

/// The colour of the category at `index` in the checklist, the same in every
/// tab.
pub(super) fn category_color(index: usize) -> Color32
{
    let shaded = ROUND_SHADES.iter().flat_map(|part| {
        return CATEGORY_COLORS.iter().map(move |color| return theme::mixed(*color, ROUND_SHADE, *part));
    });
    let colors = CATEGORY_COLORS.into_iter().chain(LATER_CATEGORY_COLORS).chain(shaded);
    return colors.cycle().nth(index).unwrap_or(UNKNOWN);
}

pub(super) fn state_color(state: MarkerState) -> Color32
{
    return match state
    {
        MarkerState::Done => DONE,
        MarkerState::Missing => MISSING,
        MarkerState::Unknown => UNKNOWN,
    };
}

/// The colour of something that ends, by how soon.
pub(super) fn urgency_color(urgency: Urgency) -> Color32
{
    return match urgency
    {
        Urgency::Next => ENDS_NEXT,
        Urgency::Near => ENDS_SOON,
        Urgency::Far => ENDS_LATER,
    };
}

/// How a marker stands to the player: what its look says besides the category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing
{
    Open,
    Done,
    Unknown,
    Later,
    /// It can be done now, but the story takes it back again.
    InVain,
    Missed,
}

impl Standing
{
    pub(super) fn of(marker: &MapMarker) -> Self
    {
        return match (marker.state, marker.standing.as_ref().map(|standing| return &standing.availability))
        {
            (MarkerState::Done, _) => Self::Done,
            _ if marker.standing.as_ref().is_some_and(ItemStanding::is_in_vain) => Self::InVain,
            (_, Some(Availability::Later(_))) => Self::Later,
            (_, Some(Availability::Missed { .. })) => Self::Missed,
            (MarkerState::Unknown, _) => Self::Unknown,
            (MarkerState::Missing, _) => Self::Open,
        };
    }

    pub(super) fn color(self) -> Color32
    {
        return match self
        {
            Self::Open => MISSING,
            Self::Done => DONE,
            Self::Unknown => UNKNOWN,
            Self::Later | Self::InVain => COMES_LATER,
            Self::Missed => MISSED,
        };
    }

    pub(super) fn word(self) -> &'static str
    {
        return match self
        {
            Self::Open => "missing",
            Self::Done => "done",
            Self::Unknown => "not recorded",
            Self::Later => "comes later",
            Self::InVain => "better later",
            Self::Missed => "missed",
        };
    }

    /// What there is to say about an item that stands like this.
    pub(super) fn hint(self) -> &'static Hint
    {
        return match self
        {
            Self::Open => &hints::marker_card::MISSING,
            Self::Done => &hints::marker_card::DONE,
            Self::Unknown => &hints::marker_card::NOT_RECORDED,
            Self::Later => &hints::marker_card::COMES_LATER,
            Self::InVain => &hints::marker_card::BETTER_LATER,
            Self::Missed => &hints::marker_card::MISSED,
        };
    }
}

/// The ring around a marker whose time ends; none around the others.
pub(super) fn ending_ring(marker: &MapMarker) -> Option<Stroke>
{
    let ending = marker.standing.as_ref()?.availability.ending()?;
    return Some(Stroke::new(2.5_f32, urgency_color(ending.urgency())));
}

pub(super) fn missed_color() -> Color32
{
    return MISSED;
}

/// The colour that tells an item apart by when it can be done; none for one
/// that can be done now and stays.
pub(super) fn availability_color(availability: &Availability) -> Option<Color32>
{
    return match availability
    {
        Availability::Now { .. } => availability.ending().map(|ending| return urgency_color(ending.urgency())),
        Availability::Missed { .. } => Some(MISSED),
        Availability::Later(_) | Availability::Unsaid => None,
    };
}


/// The part of a mark's radius that what is inside it takes.
const CORE_SHARE: f32 = 0.42;

/// The outlines that tell categories apart where the package gives them no
/// symbol, in the order of the checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkShape
{
    Circle,
    Square,
    Diamond,
    Triangle,
    Hexagon,
    Wedge,
}

impl MarkShape
{
    const ALL: [MarkShape; 6] =
    [
        MarkShape::Circle,
        MarkShape::Square,
        MarkShape::Diamond,
        MarkShape::Triangle,
        MarkShape::Hexagon,
        MarkShape::Wedge,
    ];

    /// The corners of the shape around the origin, about one unit from it.
    fn corners(self) -> Vec<Vec2>
    {
        return match self
        {
            MarkShape::Circle => Vec::new(),
            MarkShape::Square => vec![vec2(-0.85, -0.85), vec2(0.85, -0.85), vec2(0.85, 0.85), vec2(-0.85, 0.85)],
            MarkShape::Diamond => vec![vec2(0.0, -1.2), vec2(1.2, 0.0), vec2(0.0, 1.2), vec2(-1.2, 0.0)],
            MarkShape::Triangle => vec![vec2(0.0, -1.2), vec2(1.15, 0.85), vec2(-1.15, 0.85)],
            MarkShape::Hexagon => vec![
                vec2(-0.55, -0.95), vec2(0.55, -0.95), vec2(1.1, 0.0),
                vec2(0.55, 0.95), vec2(-0.55, 0.95), vec2(-1.1, 0.0),
            ],
            MarkShape::Wedge => vec![vec2(-1.15, -0.85), vec2(1.15, -0.85), vec2(0.0, 1.2)],
        };
    }

    fn paint(self, painter: &egui::Painter, center: Pos2, radius: f32, color: Color32)
    {
        let corners = self.corners();
        if corners.is_empty()
        {
            painter.circle_filled(center, radius, color);
            return;
        }
        let points = corners
            .into_iter()
            .map(|corner| return pos2(center.x + corner.x * radius, center.y + corner.y * radius))
            .collect();
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}

/// What is drawn inside a shape once every shape has had its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkCore
{
    Empty,
    Dot,
    Bar,
    Post,
    Ring,
}

/// A circle and a polygon in the middle of a square of 24 units, as SVG writes a path.
fn round_path(radius: f32) -> String
{
    let (left, wide) = (12.0 - radius, 2.0 * radius);
    return format!("M{left:.2} 12a{radius:.2} {radius:.2} 0 1 0 {wide:.2} 0a{radius:.2} {radius:.2} 0 1 0 -{wide:.2} 0z");
}

fn corner_path(corners: impl IntoIterator<Item = [f32; 2]>) -> String
{
    let points: Vec<String> = corners.into_iter().map(|[x, y]| return format!("{:.2} {:.2}", 12.0 + x, 12.0 + y)).collect();
    return format!("M{}z", points.join("L"));
}

/// The sign of one category without a symbol: a shape and what is inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CategoryMark
{
    shape: MarkShape,
    core: MarkCore,
}

impl CategoryMark
{
    const CORES: [MarkCore; 5] = [MarkCore::Empty, MarkCore::Dot, MarkCore::Bar, MarkCore::Post, MarkCore::Ring];

    /// The mark of the category at `index`; they repeat after the last.
    fn of_category(index: usize) -> Self
    {
        let marks = Self::CORES
            .into_iter()
            .flat_map(|core| return MarkShape::ALL.map(|shape| return CategoryMark { shape, core }));
        return marks.cycle().nth(index).unwrap_or(CategoryMark { shape: MarkShape::Circle, core: MarkCore::Empty });
    }

    /// The same on a square of 24 units, as SVG writes a path. What is inside is a hole.
    fn path(self) -> String
    {
        const RADIUS: f32 = 9.0;
        let reach = RADIUS * CORE_SHARE;
        let corners = self.shape.corners();
        let shape = if corners.is_empty() { round_path(RADIUS) } else { corner_path(corners.into_iter().map(|corner| return [corner.x * RADIUS, corner.y * RADIUS])) };
        let bar = |[x, y]: [f32; 2]| return corner_path([[-x, -y], [x, -y], [x, y], [-x, y]]);
        let core = match self.core
        {
            MarkCore::Empty => String::new(),
            MarkCore::Dot => round_path(reach),
            MarkCore::Ring => round_path(reach * 1.3) + &round_path(reach * 0.7),
            MarkCore::Bar => bar([reach * 1.4, reach * 0.5]),
            MarkCore::Post => bar([reach * 0.5, reach * 1.4]),
        };
        return shape + &core;
    }

    fn paint(self, painter: &egui::Painter, center: Pos2, radius: f32, [color, ground]: [Color32; 2])
    {
        self.shape.paint(painter, center, radius, color);
        let reach = radius * CORE_SHARE;
        match self.core
        {
            MarkCore::Empty =>
            {}
            MarkCore::Dot =>
            {
                painter.circle_filled(center, reach, ground);
            }
            MarkCore::Ring =>
            {
                painter.circle_stroke(center, reach, Stroke::new(reach * 0.6, ground));
            }
            MarkCore::Bar =>
            {
                let ends = [pos2(center.x - reach * 1.4, center.y), pos2(center.x + reach * 1.4, center.y)];
                painter.line_segment(ends, Stroke::new(reach, ground));
            }
            MarkCore::Post =>
            {
                let ends = [pos2(center.x, center.y - reach * 1.4), pos2(center.x, center.y + reach * 1.4)];
                painter.line_segment(ends, Stroke::new(reach, ground));
            }
        }
    }
}

/// From this radius on, a marker has room for the sign of its category.
const SIGN_RADIUS: f32 = 7.0;

/// Whether a mark that waits for something says what it is, or is only a ring.
pub(super) fn says_what_waits(radius: f32) -> bool
{
    return radius >= SIGN_RADIUS;
}

/// What lies behind the sign of a marker that is not bright.
const DARK_GROUND: Color32 = Color32::from_rgb(28, 34, 43);

/// The height of a symbol against the radius of its badge.
const SYMBOL_SHARE: f32 = 1.3;

/// The longer side of a game's icon against the radius of the badge that it stands
/// for: without a ground of its own it needs to be larger.
const ICON_SHARE: f32 = 2.5;

/// The same on the hollow badge of what comes later, and how much larger that badge
/// is than one with a sign.
const LATER_ICON_SHARE: f32 = 1.75;
const LATER_ICON_BADGE: f32 = 1.2;

/// The longer side of a game's icon against the height of its tile.
const TILE_ICON_SHARE: f32 = 0.76;

/// What a category looks like everywhere: its colour, and the icon of the game, the
/// symbol that the package gives it or a shape of its own.
#[derive(Clone, Copy)]
pub(super) struct CategoryLook<'a>
{
    pub(super) color: Color32,
    symbol: Option<&'a str>,
    /// The name of the game's own icon. It is painted when the game has it and the
    /// user wants to see it.
    icon: Option<&'a str>,
    mark: CategoryMark,
}

impl<'a> CategoryLook<'a>
{
    /// The look of the category at `index` in the checklist.
    pub(super) fn new(index: usize, symbol: Option<&'a str>) -> Self
    {
        return Self { color: category_color(index), symbol, icon: None, mark: CategoryMark::of_category(index) };
    }

    /// The same with the icon that the game itself draws there.
    pub(super) fn with_icon(self, icon: Option<&'a str>) -> Self
    {
        return Self { icon, ..self };
    }

    /// The name of the game's own icon.
    pub(super) fn icon_name(self) -> Option<&'a str>
    {
        return self.icon;
    }

    /// The colour as a style sheet writes it.
    pub(super) fn color_in_words(self) -> String
    {
        let [red, green, blue, _] = self.color.to_array();
        return format!("#{red:02x}{green:02x}{blue:02x}");
    }

    /// Its symbol, or its shape as a path.
    pub(super) fn sign_in_words(self) -> Sign
    {
        return match self.symbol
        {
            Some(symbol) => Sign { letter: symbol.to_string(), ..Sign::default() },
            None => Sign { shape: self.mark.path(), ..Sign::default() },
        };
    }

    fn game_icon(self, painter: &egui::Painter) -> Option<GameIcon>
    {
        return self.icon.and_then(|name| return GameIcon::named(painter.ctx(), name));
    }

    /// The tile that stands before the category's name.
    pub(super) fn paint_tile(self, painter: &egui::Painter, area: Rect)
    {
        if let Some(icon) = self.game_icon(painter)
        {
            paint_tile(painter, area, theme::mixed(DARK_GROUND, self.color, 0.58));
            icon.paint(painter, area.center(), area.height() * TILE_ICON_SHARE, false);
            return;
        }
        paint_tile(painter, area, self.color);
        self.paint_sign(painter, area.center(), area.height() * 0.48, [INK, self.color]);
    }

    /// The tile of what comes later, hollow as its marker on the map is: the
    /// ground of the page shows through, in the dark and in the light look.
    pub(super) fn paint_later_tile(self, ui: &egui::Ui, area: Rect)
    {
        let (painter, colors) = (ui.painter(), theme::colors(ui));
        let ink = theme::mixed(self.color, colors.muted, 0.6);
        paint_tile(painter, area, theme::mixed(colors.surface, ink, 0.45));
        let icon = self.game_icon(painter);
        // Most icons have a black rim, which a dark page would swallow.
        let ground = if icon.is_some() { theme::mixed(colors.surface, ink, 0.22) } else { colors.surface };
        paint_tile(painter, area.shrink((area.height() * 0.045).max(1.0)), ground);
        match icon
        {
            Some(icon) => icon.paint(painter, area.center(), area.height() * TILE_ICON_SHARE, true),
            None => self.paint_sign(painter, area.center(), area.height() * 0.48, [ink, colors.surface]),
        }
    }

    /// The tile of a category that is complete: its own sign on green ground, so that
    /// complete ones are still told apart.
    pub(super) fn paint_done_tile(self, ui: &egui::Ui, area: Rect)
    {
        let (painter, colors) = (ui.painter(), theme::colors(ui));
        let ground = theme::mixed(colors.surface, colors.done, 0.22);
        paint_tile(painter, area, ground);
        match self.game_icon(painter)
        {
            Some(icon) => icon.paint(painter, area.center(), area.height() * TILE_ICON_SHARE, false),
            None => self.paint_sign(painter, area.center(), area.height() * 0.48, [colors.done, ground]),
        }
    }

    /// The tile in a line of text.
    pub(super) fn tile(self, ui: &mut egui::Ui, side: f32) -> egui::Response
    {
        let (cell, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
        self.paint_tile(ui.painter(), cell);
        return response;
    }

    fn paint_sign(self, painter: &egui::Painter, center: Pos2, radius: f32, [ink, ground]: [Color32; 2])
    {
        match self.symbol
        {
            Some(symbol) => paint_sign(painter, center, radius * SYMBOL_SHARE, ink, symbol),
            None => self.mark.paint(painter, center, radius * 0.52, [ink, ground]),
        }
    }

    /// A marker on the map. What can be done now is a bright badge with a white
    /// edge, what comes later a smaller one that is hollow, what was missed is
    /// struck through, and what is done is a small green spot that gets a tick
    /// once there is room. The game's own icon stands without a badge, as it does on
    /// the game's map, until it is dull: a grey letter would be lost among grey roads.
    pub(super) fn paint_marker(self, painter: &egui::Painter, center: Pos2, radius: f32, standing: Standing)
    {
        if standing == Standing::Done
        {
            let radius = (radius * 0.56).max(2.8);
            painter.circle(center, radius, theme::mixed(DONE, DARK_GROUND, 0.28), Stroke::new(1.2_f32, INK));
            if radius >= 5.0
            {
                Icon::Check.paint(painter, center, radius * 1.5, Color32::WHITE);
            }
            return;
        }
        let dull = theme::mixed(self.color, Color32::from_rgb(134, 143, 158), 0.6);
        let (radius, fill, edge, ink) = match standing
        {
            Standing::Later | Standing::InVain => (radius * 0.84, DARK_GROUND, dull, dull),
            Standing::Missed => (radius * 0.9, theme::mixed(self.color, Color32::from_rgb(92, 70, 76), 0.75), MISSED, INK),
            Standing::Open | Standing::Unknown | Standing::Done => (radius, self.color, Color32::WHITE, INK),
        };
        // The spot from afar grows into a badge with a sign, or into the game's icon.
        let has_room = radius >= SIGN_RADIUS * 0.84;
        let badge = |radius: f32| {
            painter.circle_filled(pos2(center.x, center.y + 1.0), radius + 2.0, Color32::from_black_alpha(95));
            painter.circle(center, radius, fill, Stroke::new((radius * 0.15).clamp(1.0, 2.0), edge));
        };
        match has_room.then(|| return self.game_icon(painter)).flatten()
        {
            Some(icon) if matches!(standing, Standing::Later | Standing::InVain) =>
            {
                badge(radius * LATER_ICON_BADGE);
                icon.paint(painter, center, radius * LATER_ICON_SHARE, true);
            }
            Some(icon) => icon.paint(painter, center, radius * ICON_SHARE, standing == Standing::Missed),
            None =>
            {
                badge(radius);
                if has_room
                {
                    self.paint_sign(painter, center, radius, [ink, fill]);
                }
            }
        }
        if standing == Standing::Missed
        {
            let reach = radius * 0.72;
            let ends = [pos2(center.x - reach, center.y + reach), pos2(center.x + reach, center.y - reach)];
            painter.line_segment(ends, Stroke::new((radius * 0.42).max(2.5), DARK_GROUND));
            painter.line_segment(ends, Stroke::new((radius * 0.2).max(1.2), MISSED));
        }
        if standing == Standing::Unknown
        {
            painter.circle_stroke(center, radius + 2.5, Stroke::new(1.5_f32, UNKNOWN));
        }
    }
}

impl CategoryLook<'_>
{
    /// The quiet mark of a place that has nothing of the checklist: smaller, and with a dark
    /// edge in place of the bright one.
    pub(super) fn paint_plain_venue(self, painter: &egui::Painter, center: Pos2, side: f32)
    {
        let fill = theme::mixed(self.color, DARK_GROUND, 0.22);
        let area = Rect::from_center_size(center, Vec2::splat(side));
        painter.rect(area, side * 0.26, fill, Stroke::new(1.2_f32, DARK_GROUND), egui::StrokeKind::Middle);
        if side >= SIGN_RADIUS * 1.5
        {
            self.paint_sign(painter, center, side * 0.48, [INK, fill]);
        }
    }

    /// The mark of a place that many items share, such as a shop: a square with the sign of
    /// what it has. The bar at its foot says how much of that is done, once there is room.
    pub(super) fn paint_venue(self, painter: &egui::Painter, center: Pos2, side: f32, standing: Standing, share: f32)
    {
        let dull = theme::mixed(self.color, Color32::from_rgb(134, 143, 158), 0.6);
        let (side, fill, edge, ink) = match standing
        {
            Standing::Done => (side * 0.72, theme::mixed(DONE, DARK_GROUND, 0.28), INK, Color32::WHITE),
            Standing::Later | Standing::InVain | Standing::Missed => (side * 0.88, DARK_GROUND, dull, dull),
            Standing::Open | Standing::Unknown => (side, self.color, Color32::WHITE, INK),
        };
        let area = Rect::from_center_size(center, Vec2::splat(side));
        let corner = side * 0.26;
        let stroke = Stroke::new((side * 0.08).clamp(1.0, 2.0), edge);
        painter.rect_filled(area.expand(1.6).translate(vec2(0.0, 1.0)), corner + 1.6, Color32::from_black_alpha(95));
        painter.rect(area, corner, fill, stroke, egui::StrokeKind::Middle);
        if side < SIGN_RADIUS * 1.7
        {
            return;
        }
        if standing == Standing::Done
        {
            Icon::Check.paint(painter, center, side * 0.74, ink);
            return;
        }
        let has_bar = side >= LEAST_BARRED_SIDE && share > 0.0;
        let sign = if has_bar { pos2(center.x, center.y - side * 0.09) } else { center };
        self.paint_sign(painter, sign, side * if has_bar { 0.42 } else { 0.48 }, [ink, fill]);
        if has_bar
        {
            let foot = area.bottom() - side * 0.17;
            let bar = Rect::from_x_y_ranges(area.x_range().shrink(side * 0.16), foot - side * 0.05..=foot + side * 0.05);
            paint_bar(painter, bar, share, [Color32::WHITE, Color32::from_black_alpha(130)]);
        }
    }
}

/// From this side on such a square has room for the bar.
const LEAST_BARRED_SIDE: f32 = 19.0;

/// A mark with the word that explains it, which stay on one line. What there is to say
/// about it is told by who draws it.
pub(super) fn legend_entry(ui: &mut egui::Ui, color: Color32, word: &str)
{
    let ink = colors(ui).muted;
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let galley = ui.painter().layout_no_wrap(word.to_string(), font, ink);
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL + galley.size().x, MARK_CELL), egui::Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, word));
    ui.painter().circle_filled(pos2(cell.left() + LIST_MARK + 1.0, cell.center().y), LIST_MARK, color);
    ui.painter().galley(pos2(cell.left() + MARK_CELL - 2.0, cell.center().y - galley.size().y / 2.0), galley, ink);
}

/// The checklist's own box, framed when the user asked for another state: filled with a tick when done, empty when
/// missing, a dash when the save does not say. Its state is told by who draws it, together with what a click does.
pub(super) fn checklist_box(ui: &mut egui::Ui, state: MarkerState, can_click: bool, is_asked: bool) -> egui::Response
{
    let sense = if can_click { egui::Sense::click() } else { egui::Sense::hover() };
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), sense);
    let colors = colors(ui);
    let is_near = can_click && (response.hovered() || response.has_focus());
    let square = Rect::from_center_size(cell.center(), Vec2::splat(MARK_CELL - 2.0));
    let corner = CornerRadius::same(5);
    let edge = match (is_asked, is_near)
    {
        (true, _) => Stroke::new(2.0_f32, colors.accent),
        (false, true) => Stroke::new(1.5_f32, colors.accent),
        (false, false) => Stroke::new(1.4_f32, if can_click { colors.faint } else { colors.line }),
    };
    // On a light plate a gray box looks as if it could not be clicked.
    let hollow = if can_click && !ui.visuals().dark_mode { colors.surface } else { colors.sunken };
    let painter = ui.painter();
    match state
    {
        MarkerState::Done =>
        {
            let edge = if is_asked || is_near { edge } else { Stroke::NONE };
            painter.rect(square, corner, DONE, edge, egui::StrokeKind::Outside);
            Icon::Check.paint(painter, square.center(), square.width() * 0.8, Color32::WHITE);
        }
        MarkerState::Missing =>
        {
            painter.rect(square, corner, hollow, edge, egui::StrokeKind::Inside);
        }
        MarkerState::Unknown =>
        {
            painter.rect(square, corner, hollow, edge, egui::StrokeKind::Inside);
            Icon::Minus.paint(painter, square.center(), square.width() * 0.7, UNKNOWN);
        }
    }
    return response;
}

/// What stands before an item without a box: a tick when it is done, a dash when the save does
/// not say, else a point. Nothing about it looks as if it could be clicked.
pub(super) fn state_sign(ui: &mut egui::Ui, state: MarkerState) -> egui::Response
{
    let (cell, response) = ui.allocate_exact_size(vec2(MARK_CELL, MARK_CELL), egui::Sense::hover());
    let (painter, colors) = (ui.painter(), colors(ui));
    match state
    {
        MarkerState::Done => Icon::Check.paint(painter, cell.center(), MARK_CELL * 0.8, colors.done),
        MarkerState::Missing =>
        {
            painter.circle_filled(cell.center(), 2.5, colors.faint);
        }
        MarkerState::Unknown => Icon::Minus.paint(painter, cell.center(), MARK_CELL * 0.6, colors.faint),
    }
    return response;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::window::context_with_icons;

    /// How many pictures are painted, beside plain shapes and letters.
    fn pictures(context: &egui::Context, mut paint: impl FnMut(&egui::Ui)) -> usize
    {
        let output = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| paint(ui));
        });
        return output.shapes.iter().filter(|clipped| return clipped.shape.texture_id() != egui::TextureId::default()).count();
    }

    #[test]
    fn the_game_s_icon_stands_where_there_is_room_and_something_is_left_to_do()
    {
        let context = context_with_icons(&["a_shop"]);
        let look = CategoryLook::new(3, Some("S")).with_icon(Some("a_shop"));
        let marker = |radius: f32, standing: Standing| {
            return pictures(&context, |ui| look.paint_marker(ui.painter(), pos2(50.0, 50.0), radius, standing));
        };
        for standing in [Standing::Open, Standing::Later, Standing::Missed, Standing::Unknown]
        {
            assert_eq!(marker(11.0, standing), 1, "{standing:?}");
            assert_eq!(marker(4.0, standing), 0, "from afar {standing:?} is a spot");
        }
        assert_eq!(marker(11.0, Standing::Done), 0, "what is done stays a small green spot");
        let tile = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(30.0));
        assert_eq!(pictures(&context, |ui| look.paint_tile(ui.painter(), tile)), 1);
        assert_eq!(pictures(&context, |ui| look.paint_later_tile(ui, tile)), 1);
        assert_eq!(pictures(&context, |ui| look.paint_done_tile(ui, tile)), 1);
    }

    #[test]
    fn an_icon_that_the_game_does_not_have_leaves_the_symbol()
    {
        let context = context_with_icons(&["a_shop"]);
        for look in [CategoryLook::new(3, Some("S")), CategoryLook::new(3, Some("S")).with_icon(Some("unheard_of"))]
        {
            assert_eq!(pictures(&context, |ui| look.paint_marker(ui.painter(), pos2(50.0, 50.0), 11.0, Standing::Open)), 0);
        }
    }

    #[test]
    fn no_two_categories_of_a_game_look_the_same()
    {
        let marks: Vec<CategoryMark> = (0..30).map(CategoryMark::of_category).collect();
        for (index, mark) in marks.iter().enumerate()
        {
            assert_eq!(marks.iter().position(|other| return other == mark), Some(index));
        }
        let colors: Vec<Color32> = (0..48).map(category_color).collect();
        for (index, color) in colors.iter().enumerate()
        {
            assert_eq!(colors.iter().position(|other| return other == color), Some(index), "the colour of category {index}");
        }
    }

    #[test]
    fn the_second_twelve_colours_are_told_apart_from_all_of_the_first_two_rounds()
    {
        for later in 12..24
        {
            for other in (0..24).filter(|other| return *other != later)
            {
                let apart = theme::apart(category_color(later), category_color(other));
                assert!(apart >= 0.1, "the colours of category {later} and {other} are {apart} apart");
            }
        }
    }
}
