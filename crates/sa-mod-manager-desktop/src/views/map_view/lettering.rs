//! What is written on the map: the names of the districts, and short notes on
//! plates that can be read on any part of the picture.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::collections::BTreeMap;
use super::super::super::theme;
use super::super::super::window::{DistrictLabel, MapLook};

/// The colour of the names on each look of the map, and of what lies around the
/// letters so that they can be read on any ground.
pub(super) fn name_inks(look: MapLook) -> [Color32; 2]
{
    return match look
    {
        MapLook::Original => [Color32::from_rgb(252, 253, 255), Color32::from_rgb(9, 12, 18)],
        MapLook::CalmDark => [Color32::from_rgb(208, 217, 230), Color32::from_rgb(14, 18, 26)],
        MapLook::CalmLight => [Color32::from_rgb(52, 61, 77), Color32::from_rgb(240, 243, 248)],
    };
}

/// What lies around the letters, from the outside in: how far out, and how
/// dense. The outer rings fade into the map; the inner one is an edge that a
/// white roof does not shine through.
const HALO_RINGS: [(f32, f32); 3] = [(3.4, 0.10), (2.3, 0.28), (1.3, 0.85)];

/// The directions of a ring, near enough to each other to leave no gap.
const HALO_DIRECTIONS: [(f32, f32); 8] =
    [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)];

/// Write a name with its halo, at the left upper corner `at`.
fn write_name(painter: &egui::Painter, at: Pos2, galley: &std::sync::Arc<egui::Galley>, [ink, halo]: [Color32; 2])
{
    for (reach, density) in HALO_RINGS
    {
        for (right, down) in HALO_DIRECTIONS
        {
            let place = pos2(at.x + right * reach, at.y + down * reach);
            painter.galley(place, galley.clone(), halo.gamma_multiply(density));
        }
    }
    painter.galley(at, galley.clone(), ink);
}

/// The size of a district's name, by how large the district is on the screen.
const SMALLEST_NAME: f32 = 12.0;
const LARGEST_NAME: f32 = 19.0;
/// A part of a region is not written as large as the region, however wide it is.
const LARGEST_PART: f32 = 15.0;
/// The part of a district's width its name takes at the most, when it can.
const NAME_SHARE: f32 = 0.12;

/// The part of the canvas a district may fill and still be named: from inside
/// one, the names of its parts say more.
const MOST_OF_CANVAS: f32 = 0.85;

/// How much a name may be wider than its district.
const NAME_OVERHANG: f32 = 1.25;

/// How far beside a name a click still means it.
const NAME_TARGET: f32 = 3.0;

/// The room two names keep between each other.
const NAME_ROOM: f32 = 14.0;

/// How much of itself a name lets marks cover rather than to go as far aside as
/// its district is large.
const NEARNESS: f32 = 0.25;

/// The room a name keeps from a mark.
const MARK_ROOM: f32 = 2.0;

/// The room between the letters of a name, by their size.
const NAME_SPACING: f32 = 0.05;

/// How far a name may go up or down out of the way, in its own heights, and to
/// the sides, in its own widths. What is tried first is nearer to the middle.
const STEPS_DOWN: [f32; 17] =
    [0.0, -0.4, 0.4, -0.8, 0.8, -1.2, 1.2, -1.6, 1.6, -2.0, 2.0, -2.4, 2.4, -3.0, 3.0, -3.6, 3.6];
const STEPS_ASIDE: [f32; 13] = [0.0, -0.12, 0.12, -0.25, 0.25, -0.37, 0.37, -0.5, 0.5, -0.65, 0.65, -0.8, 0.8];

/// How far from its middle a district still counts as the same place, by its
/// own size.
const NAME_REACH: f32 = 0.4;

/// The part of a name that marks may cover at the most: a region keeps its name
/// even in a crowd. Of a part of one, a name with a letter hidden is worse than none.
const MOST_COVERED: f32 = 0.004;
const MOST_COVERED_REGION: f32 = 0.15;

pub(super) const PLATE: Color32 = Color32::from_rgba_premultiplied(17, 21, 28, 225);
pub(super) const PLATE_EDGE: Color32 = Color32::from_rgb(58, 68, 82);
pub(super) const PLATE_TEXT: Color32 = Color32::from_rgb(232, 237, 244);

/// The room a name keeps from the edge of the map and from a plate.
const PLATE_ROOM: f32 = 6.0;

/// What lies on the map where a name would go.
#[derive(Default)]
pub(super) struct Obstacles
{
    /// Markers may cover a little of a name.
    pub(super) marks: Vec<Rect>,
    /// Buttons, legends and other words on plates cover nothing of it.
    pub(super) plates: Vec<Rect>,
}

/// How much of `area` the marks cover, about.
pub(super) fn covered_share(area: Rect, covered: &[Rect]) -> f32
{
    let shared = covered.iter().map(|mark| return mark.intersect(area)).filter(|part| return part.is_positive());
    return shared.map(|part| return part.area()).sum::<f32>() / area.area().max(1.0);
}

/// Where a name of `letters` size stands best in a district of `size`: in the
/// middle, or as near to it as marks leave room, and whole on the canvas. A district whose middle is under
/// another name has none: it is a part of the place that is named there.
fn free_place(canvas: Rect, middle: Pos2, size: egui::Vec2, letters: egui::Vec2, taken: &[Rect], obstacles: &Obstacles, most: f32) -> Option<Rect>
{
    // A little less than what it slides along with, which is not exact.
    let whole = canvas.shrink(PLATE_ROOM - 1.0);
    let is_under_plate = |area: Rect| return obstacles.plates.iter().any(|plate| return plate.intersects(area.expand(PLATE_ROOM)));
    let is_free = |area: Rect| return !taken.iter().any(|other| return other.intersects(area.expand(NAME_ROOM)));
    if !is_free(Align2::CENTER_CENTER.anchor_size(middle, letters))
    {
        return None;
    }
    let along = |size: f32, letters: f32| return size * NAME_REACH * 2.0 + letters + MARK_ROOM * 2.0;
    let reach = Rect::from_center_size(middle, vec2(along(size.x, letters.x), along(size.y, letters.y)));
    let marks: Vec<Rect> = obstacles.marks.iter().filter(|mark| return mark.intersects(reach)).copied().collect();
    let mut best: Option<(f32, Rect)> = None;
    for aside in STEPS_ASIDE.map(|step| return step * letters.x)
    {
        for down in STEPS_DOWN.map(|step| return step * letters.y)
        {
            let is_inside = aside.abs() <= size.x * NAME_REACH && down.abs() <= size.y * NAME_REACH;
            let area = Align2::CENTER_CENTER.anchor_size(pos2(middle.x + aside, middle.y + down), letters);
            if !is_inside || !whole.contains_rect(area) || !is_free(area) || is_under_plate(area)
            {
                continue;
            }
            let share = covered_share(area.expand(MARK_ROOM), &marks);
            if share <= 0.0
            {
                return Some(area);
            }
            let away = aside.abs() / size.x.max(1.0) + down.abs() / size.y.max(1.0);
            let cost = share + away * NEARNESS;
            if share <= most && best.is_none_or(|(least, _)| return cost < least)
            {
                best = Some((cost, area));
            }
        }
    }
    return best.map(|(_, area)| return area);
}

/// The middle of a name that is whole on the canvas: near an edge it slides
/// along with the map, and is not cut off.
fn whole_on(canvas: Rect, middle: Pos2, letters: egui::Vec2) -> Pos2
{
    let room = canvas.shrink(PLATE_ROOM).shrink2(vec2(letters.x / 2.0, letters.y / 2.0));
    // A canvas narrower than the name has no such place, and gets no name.
    let along = |middle: f32, room: egui::Rangef| return if room.min <= room.max { room.clamp(middle) } else { middle };
    return pos2(along(middle.x, room.x_range()), along(middle.y, room.y_range()));
}

/// Which names stand out, and whether the others are written.
#[derive(Clone, Copy, Default)]
pub(super) struct NameChoice<'n>
{
    /// The places that were picked. Their names are always written.
    pub(super) outlined: &'n [&'n str],
    /// Where the pointer is, when a click there would be one on a name.
    pub(super) pointer: Option<Pos2>,
    pub(super) only_outlined: bool,
    /// What is written under a name, by the name.
    pub(super) figures: Option<&'n BTreeMap<String, Figure>>,
}

/// A figure that belongs to a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Figure
{
    pub(super) words: String,
    /// Whether it says what the ground under it does, so that it can stand alone where
    /// the name is too long for the place.
    pub(super) is_of_ground: bool,
}

/// The size of a figure by that of the name over it.
const FIGURE_SIZE: f32 = 0.92;

/// A name with its figure, or one of the two.
struct Words
{
    /// Each with its left upper corner, from that of all of them.
    lines: Vec<(egui::Vec2, std::sync::Arc<egui::Galley>)>,
    size: egui::Vec2,
}

impl Words
{
    /// Lines under each other, each in the middle.
    fn stacked(lines: impl IntoIterator<Item = std::sync::Arc<egui::Galley>>) -> Self
    {
        let lines: Vec<std::sync::Arc<egui::Galley>> = lines.into_iter().collect();
        let width = lines.iter().map(|line| return line.size().x).fold(0.0, f32::max);
        let mut height = 0.0;
        let placed = lines.into_iter().map(|line| {
            let corner = vec2((width - line.size().x) / 2.0, height);
            height += line.size().y;
            return (corner, line);
        });
        let lines = placed.collect();
        return Self { lines, size: vec2(width, height) };
    }

    fn write(&self, painter: &egui::Painter, at: Pos2, inks: [Color32; 2])
    {
        for (corner, line) in &self.lines
        {
            write_name(painter, pos2(at.x + corner.x, at.y + corner.y), line, inks);
        }
    }
}

/// Name the districts that are large enough on the screen, the larger ones
/// first, no two over each other, and beside the marks where there is room.
/// Returns the name under the pointer.
pub(super) fn draw_district_names<'d>(
    painter: &egui::Painter,
    districts: &'d [DistrictLabel],
    placed: Rect,
    obstacles: &Obstacles,
    look: MapLook,
    choice: NameChoice<'_>,
) -> Option<&'d str>
{
    let inks = name_inks(look);
    let canvas = painter.clip_rect();
    let style = painter.ctx().style();
    let mut taken: Vec<Rect> = Vec::new();
    let mut pointed = None;
    let is_outlined = |district: &&DistrictLabel| return choice.outlined.contains(&district.name.as_str());
    let others = districts.iter().filter(|district| return !choice.only_outlined && !is_outlined(district));
    for district in districts.iter().filter(is_outlined).chain(others)
    {
        let is_outlined = is_outlined(&district);
        let size = vec2(district.size.x * placed.width(), district.size.y * placed.height());
        let middle = placed.lerp_inside(district.middle.to_vec2());
        let is_too_large = size.x > canvas.width() * MOST_OF_CANVAS || size.y > canvas.height() * MOST_OF_CANVAS;
        let is_in_sight = if is_outlined { canvas.intersects(Rect::from_center_size(middle, size)) } else { canvas.contains(middle) && !is_too_large };
        if !is_in_sight
        {
            continue;
        }
        // A long island that lies upright is as much of a place as a flat one.
        let (across, largest) = if district.is_region { (size.max_elem(), LARGEST_NAME) } else { (size.x, LARGEST_PART) };
        let letters = (across * NAME_SHARE).clamp(SMALLEST_NAME, largest);
        let laid = |text: &str, letters: f32| {
            let format = egui::TextFormat {
                font_id: theme::strong_font(&style, letters),
                color: Color32::PLACEHOLDER,
                extra_letter_spacing: letters * NAME_SPACING,
                ..Default::default()
            };
            return painter.layout_job(egui::text::LayoutJob::single_section(text.to_string(), format));
        };
        let name = laid(&district.name, letters);
        let figure = choice.figures.and_then(|figures| return figures.get(&district.name));
        let can_stand_alone = figure.is_some_and(|figure| return figure.is_of_ground);
        let figure = figure.map(|figure| return laid(&figure.words, letters * FIGURE_SIZE));
        let fits = |line: &std::sync::Arc<egui::Galley>| return line.size().x <= size.x * NAME_OVERHANG;
        let words = match figure
        {
            figure if is_outlined || fits(&name) => Words::stacked(std::iter::once(name).chain(figure)),
            Some(figure) if can_stand_alone && fits(&figure) => Words::stacked([figure]),
            _ => continue,
        };
        let most = if is_outlined { 1.0 } else if district.is_region { MOST_COVERED_REGION } else { MOST_COVERED };
        let middle = whole_on(canvas, middle, words.size);
        let Some(area) = free_place(canvas, middle, size, words.size, &taken, obstacles, most) else
        {
            continue;
        };
        taken.push(area);
        let is_pointed = choice.pointer.is_some_and(|pointer| return area.expand(NAME_TARGET).contains(pointer));
        if is_pointed
        {
            pointed = Some(district.name.as_str());
        }
        if is_pointed || is_outlined
        {
            underline(painter, area, inks);
        }
        words.write(painter, area.min, inks);
    }
    return pointed;
}

/// The line under a name that the pointer is on or whose boundary is shown.
fn underline(painter: &egui::Painter, area: Rect, [ink, halo]: [Color32; 2])
{
    let height = area.bottom() + 1.0;
    painter.hline(area.x_range().expand(1.5), height, Stroke::new(4.6_f32, halo.gamma_multiply(0.85)));
    painter.hline(area.x_range(), height, Stroke::new(1.6_f32, ink));
}

/// How much of the map's width a note may take, and what its plate has around the
/// words.
const MOST_OF_WIDTH: f32 = 0.6;
const NOTE_EDGES: egui::Vec2 = vec2(20.0, 11.0);

fn note_galley(painter: &egui::Painter, text: &str) -> std::sync::Arc<egui::Galley>
{
    return painter.layout(text.to_string(), FontId::proportional(13.0), PLATE_TEXT, painter.clip_rect().width() * MOST_OF_WIDTH - NOTE_EDGES.x);
}

fn plate_of(galley: &egui::Galley) -> egui::Vec2
{
    return vec2(galley.size().x + NOTE_EDGES.x, galley.size().y + NOTE_EDGES.y);
}

/// The room that [`note`] takes for this text.
pub(super) fn note_size(painter: &egui::Painter, text: &str) -> egui::Vec2
{
    return plate_of(&note_galley(painter, text));
}

/// Text on a dark plate.
pub(super) fn note(painter: &egui::Painter, position: Pos2, anchor: Align2, text: &str) -> Rect
{
    return note_within(painter, position, anchor, text, painter.clip_rect().width() * MOST_OF_WIDTH);
}

/// The plate that [`note_within`] draws.
pub(super) fn note_plate(painter: &egui::Painter, position: Pos2, anchor: Align2, text: &str, widest: f32) -> Rect
{
    let galley = painter.layout(text.to_string(), FontId::proportional(13.0), PLATE_TEXT, widest - NOTE_EDGES.x);
    return anchor.anchor_size(position, plate_of(&galley));
}

/// The same, in lines that are no longer than `widest` with the plate around them.
pub(super) fn note_within(painter: &egui::Painter, position: Pos2, anchor: Align2, text: &str, widest: f32) -> Rect
{
    let galley = painter.layout(text.to_string(), FontId::proportional(13.0), PLATE_TEXT, widest - NOTE_EDGES.x);
    let area = anchor.anchor_size(position, plate_of(&galley));
    painter.rect(area, 7.0, PLATE, Stroke::new(1.0_f32, PLATE_EDGE), egui::StrokeKind::Inside);
    painter.galley(pos2(area.left() + 10.0, area.top() + 5.5), galley, PLATE_TEXT);
    return area;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

    fn district(name: &str, middle: Pos2, width: f32) -> DistrictLabel
    {
        return DistrictLabel { name: name.to_string(), middle, size: vec2(width, width), is_region: name == "Town" };
    }

    /// The names that are written when the picture lies at `placed` with these
    /// obstacles on it, each with where it stands.
    fn written_around(districts: &[DistrictLabel], placed: Rect, obstacles: &Obstacles) -> Vec<(String, Rect)>
    {
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), SCREEN);
            draw_district_names(&painter, districts, placed, obstacles, MapLook::CalmDark, NameChoice::default());
        });
        let mut names: Vec<(String, Rect)> = Vec::new();
        for shape in &output.shapes
        {
            if let egui::Shape::Text(text) = &shape.shape
                && !names.iter().any(|(name, _)| return name == text.galley.text())
            {
                names.push((text.galley.text().to_string(), Rect::from_min_size(text.pos, text.galley.size())));
            }
        }
        return names;
    }

    fn written(districts: &[DistrictLabel], placed: Rect) -> Vec<String>
    {
        return written_around(districts, placed, &Obstacles::default()).into_iter().map(|(name, _)| return name).collect();
    }

    #[test]
    fn a_name_goes_out_of_the_way_of_a_mark_and_stays_away_from_a_crowd()
    {
        let districts = [district("Town", pos2(0.5, 0.5), 0.6)];
        let mark = Rect::from_center_size(SCREEN.center(), vec2(30.0, 16.0));
        let marks = |marks: Vec<Rect>| return Obstacles { marks, plates: Vec::new() };
        let moved = written_around(&districts, SCREEN, &marks(vec![mark]));
        let [(_, area)] = moved.as_slice() else
        {
            panic!("one name, not {}", moved.len());
        };
        assert!(!area.shrink(2.0).intersects(mark), "{area:?} lies on {mark:?}");
        assert!(written_around(&districts, SCREEN, &marks(vec![SCREEN])).is_empty());
    }

    #[test]
    fn a_name_is_not_cut_off_at_the_edge_and_not_under_a_button()
    {
        let at_the_edge = [district("Town", pos2(0.01, 0.5), 0.6)];
        let names = written_around(&at_the_edge, SCREEN, &Obstacles::default());
        let [(_, area)] = names.as_slice() else
        {
            panic!("one name, not {}", names.len());
        };
        assert!(SCREEN.contains_rect(*area), "{area:?} is cut off");
        let button = Rect::from_center_size(area.center(), vec2(36.0, 36.0));
        let beside = written_around(&at_the_edge, SCREEN, &Obstacles { marks: Vec::new(), plates: vec![button] });
        assert!(beside.iter().all(|(_, area)| return !area.intersects(button)), "{beside:?} is under {button:?}");
        assert_eq!(beside.len(), 1, "there is room beside the button");
        // A high bar leaves room only beyond the edge.
        let bar = Rect::from_min_size(pos2(area.center().x, 0.0), vec2(300.0, SCREEN.height()));
        let pressed = written_around(&at_the_edge, SCREEN, &Obstacles { marks: Vec::new(), plates: vec![bar] });
        assert!(pressed.iter().all(|(_, area)| return SCREEN.contains_rect(*area)), "{pressed:?} is cut off");
    }

    #[test]
    fn close_up_the_parts_of_a_town_are_named_and_from_afar_the_town()
    {
        let districts =
            [district("Town", pos2(0.5, 0.5), 0.6), district("Market", pos2(0.45, 0.5), 0.05), district("Dock", pos2(0.55, 0.5), 0.05)];
        assert_eq!(written(&districts, SCREEN), ["Town"]);
        let near = Rect::from_center_size(SCREEN.center(), SCREEN.size() * 3.0);
        assert_eq!(written(&districts, near), ["Market", "Dock"]);
    }

    #[test]
    fn a_part_is_not_written_as_large_as_its_region()
    {
        let districts = [district("Town", pos2(0.5, 0.3), 0.6), district("Quay", pos2(0.5, 0.8), 0.6)];
        let names = written_around(&districts, SCREEN, &Obstacles::default());
        let height = |wanted: &str| return names.iter().find(|(name, _)| return name == wanted).map(|(_, area)| return area.height());
        assert!(height("Quay").expect("it is written") < height("Town").expect("it is written"));
    }
}
