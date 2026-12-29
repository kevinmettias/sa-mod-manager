//! What is written on the map: the names of the districts, and short notes on
//! plates that can be read on any part of the picture.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::collections::BTreeMap;
use super::name_motion::NameMotion;
use super::name_room::{Form, NamedPlace, Obstacles, in_two_lines};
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

/// The room between the letters of a name, by their size.
const NAME_SPACING: f32 = 0.05;

/// How close the lines of a name are to each other, by how high they are.
const LEADING: f32 = 0.84;
/// The size of a region's name that finds no room as large as it would be.
const SMALLER: f32 = 0.82;
/// What speaks against two lines, and against smaller letters, see [`Form::cost`].
const BROKEN_COST: f32 = 0.06;
const SMALLER_COST: f32 = 0.14;

/// The part of a name that marks may cover at the most: a city keeps its name even
/// in a crowd. Of a small place, a name with a letter hidden is worse than none.
const MOST_COVERED: f32 = 0.004;
const MOST_COVERED_LARGE: f32 = 0.15;

pub(super) const PLATE: Color32 = Color32::from_rgba_premultiplied(17, 21, 28, 225);
pub(super) const PLATE_EDGE: Color32 = Color32::from_rgb(58, 68, 82);
pub(super) const PLATE_TEXT: Color32 = Color32::from_rgb(232, 237, 244);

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
    /// the name is too long for a part of a town.
    pub(super) is_of_ground: bool,
}

/// The size of a figure by that of the name over it.
const FIGURE_SIZE: f32 = 0.92;

/// A name with its figure, or one of the two.
#[derive(Clone)]
pub(super) struct Words
{
    /// Each with its left upper corner, from that of all of them.
    lines: Vec<(egui::Vec2, std::sync::Arc<egui::Galley>)>,
    size: egui::Vec2,
}

impl Words
{
    /// The lines of a name under each other, each in the middle, and its figure below.
    fn stacked(name: Vec<std::sync::Arc<egui::Galley>>, figure: Option<std::sync::Arc<egui::Galley>>) -> Self
    {
        let width = name.iter().chain(&figure).map(|line| return line.size().x).fold(0.0, f32::max);
        let (last, mut from, mut bottom) = (name.len(), 0.0, 0.0);
        let placed = name.into_iter().chain(figure).enumerate().map(|(index, line)| {
            // The figure is no line of the name, and stands a little apart.
            let top = if index < last { from } else { bottom };
            from = top + line.size().y * LEADING;
            bottom = top + line.size().y;
            return (vec2((width - line.size().x) / 2.0, top), line);
        });
        let lines = placed.collect();
        return Self { lines, size: vec2(width, bottom) };
    }

    pub(super) fn size(&self) -> egui::Vec2
    {
        return self.size;
    }

    fn form(&self, cost: f32) -> Form
    {
        return Form { size: self.size, line: self.lines.first().map_or(0.0, |(_, line)| return line.size().y), cost };
    }

    fn write(&self, painter: &egui::Painter, at: Pos2, inks: [Color32; 2])
    {
        for (corner, line) in &self.lines
        {
            write_name(painter, pos2(at.x + corner.x, at.y + corner.y), line, inks);
        }
    }
}

/// The size of the letters for a district that is `size` large on the screen.
fn letters_for(district: &DistrictLabel, size: egui::Vec2) -> f32
{
    // A long island that lies upright is as much of a place as a flat one.
    let (across, largest) = if district.is_region { (size.max_elem(), LARGEST_NAME) } else { (size.x, LARGEST_PART) };
    return (across * NAME_SHARE).clamp(SMALLEST_NAME, largest);
}

/// The ways to write the name of a district that is `size` large on the screen, the best
/// one first, each with what speaks against it.
fn ways_to_write(painter: &egui::Painter, district: &DistrictLabel, size: egui::Vec2, choice: &NameChoice<'_>) -> Vec<(Words, f32)>
{
    let style = painter.ctx().style();
    let is_outlined = choice.outlined.contains(&district.name.as_str());
    let letters = letters_for(district, size);
    let laid = |text: &str, letters: f32| {
        let format = egui::TextFormat {
            font_id: theme::strong_font(&style, letters),
            color: Color32::PLACEHOLDER,
            extra_letter_spacing: letters * NAME_SPACING,
            ..Default::default()
        };
        return painter.layout_job(egui::text::LayoutJob::single_section(text.to_string(), format));
    };
    let figure = choice.figures.and_then(|figures| return figures.get(&district.name));
    let fits = |line: &std::sync::Arc<egui::Galley>| return line.size().x <= size.x * NAME_OVERHANG;
    let smaller = (district.is_region && letters * SMALLER >= SMALLEST_NAME).then_some((letters * SMALLER, SMALLER_COST));
    let mut ways = Vec::new();
    for (letters, cost) in std::iter::once((letters, 0.0)).chain(smaller)
    {
        let whole = Some((vec![district.name.as_str()], cost));
        let broken = in_two_lines(&district.name).map(|lines| return (lines.to_vec(), cost + BROKEN_COST));
        for (lines, cost) in whole.into_iter().chain(broken)
        {
            let lines: Vec<std::sync::Arc<egui::Galley>> = lines.into_iter().map(|line| return laid(line, letters)).collect();
            if is_outlined || lines.iter().all(fits)
            {
                let figure = figure.map(|figure| return laid(&figure.words, letters * FIGURE_SIZE));
                ways.push((Words::stacked(lines, figure), cost));
            }
        }
    }
    if ways.is_empty() && district.is_region
    {
        // The sea beside a coast is long and narrow. Its letters follow its length, and
        // where they are too wide for it they are as small as it takes. Its figure alone
        // would say nothing: no edge around the ground shows what it counts.
        let lines = in_two_lines(&district.name).map_or_else(|| return vec![district.name.as_str()], |lines| return lines.to_vec());
        let widest = lines.iter().map(|line| return laid(line, letters).size().x).fold(1.0, f32::max);
        let small = (letters * size.x * NAME_OVERHANG / widest).floor();
        if small >= SMALLEST_NAME
        {
            let lines = lines.iter().map(|line| return laid(line, small)).collect();
            let figure = figure.map(|figure| return laid(&figure.words, small * FIGURE_SIZE));
            ways.push((Words::stacked(lines, figure), 0.0));
        }
    }
    else if ways.is_empty()
    {
        let alone = figure.filter(|figure| return figure.is_of_ground).map(|figure| return laid(&figure.words, letters * FIGURE_SIZE)).filter(fits);
        ways.extend(alone.map(|figure| return (Words::stacked(Vec::new(), Some(figure)), 0.0)));
    }
    return ways;
}

/// Name the districts that are large enough on the screen, the larger ones
/// first, no two over each other, and beside the marks where there is room.
/// Returns the name under the pointer, and the room it takes.
pub(super) fn draw_district_names<'d>(
    painter: &egui::Painter,
    districts: &'d [DistrictLabel],
    placed: Rect,
    obstacles: &Obstacles,
    look: MapLook,
    (choice, motion): (NameChoice<'_>, NameMotion),
) -> Option<(&'d str, Rect)>
{
    let inks = name_inks(look);
    let canvas = painter.clip_rect();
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
        let ways = ways_to_write(painter, district, size, &choice);
        let forms: Vec<Form> = ways.iter().map(|(words, cost)| return words.form(*cost)).collect();
        let is_large = letters_for(district, size) > LARGEST_PART;
        let most_covered = if is_outlined { 1.0 } else if is_large { MOST_COVERED_LARGE } else { MOST_COVERED };
        let place = NamedPlace { canvas, middle, size, forms: &forms, most_covered, earlier: motion.earlier(&district.name) };
        let Some((found, words)) = place.find(&taken, obstacles).and_then(|found| return Some((found, &ways.get(found.stand.form)?.0))) else
        {
            continue;
        };
        taken.push(found.area);
        let (area, opacity) = motion.step(&district.name, district.middle, &found, words);
        let inks = inks.map(|ink| return ink.gamma_multiply(opacity));
        let is_pointed = choice.pointer.is_some_and(|pointer| return area.expand(NAME_TARGET).contains(pointer));
        if is_pointed
        {
            pointed = Some((district.name.as_str(), area));
        }
        if is_pointed || is_outlined
        {
            underline(painter, area, inks);
        }
        words.write(painter, area.min, inks);
    }
    for leaving in motion.leave(painter.ctx(), placed)
    {
        leaving.words.write(painter, leaving.corner, inks.map(|ink| return ink.gamma_multiply(leaving.opacity)));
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
            draw_district_names(&painter, districts, placed, obstacles, MapLook::CalmDark, (NameChoice::default(), NameMotion::still()));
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
        let marks = |marks: Vec<Rect>| return Obstacles { marks, ..Obstacles::default() };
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
        let beside = written_around(&at_the_edge, SCREEN, &Obstacles { plates: vec![button], ..Obstacles::default() });
        assert!(beside.iter().all(|(_, area)| return !area.intersects(button)), "{beside:?} is under {button:?}");
        assert_eq!(beside.len(), 1, "there is room beside the button");
        // A high bar leaves room only beyond the edge.
        let bar = Rect::from_min_size(pos2(area.center().x, 0.0), vec2(300.0, SCREEN.height()));
        let pressed = written_around(&at_the_edge, SCREEN, &Obstacles { plates: vec![bar], ..Obstacles::default() });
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
    fn a_figure_stands_alone_for_a_part_of_a_town_and_never_for_a_region()
    {
        let figure = |words: &str| return Figure { words: words.to_string(), is_of_ground: true };
        let figures = BTreeMap::from([("Pacific Ocean".to_string(), figure("1/62")), ("Rancho Heights".to_string(), figure("0/3"))]);
        let choice = NameChoice { figures: Some(&figures), ..NameChoice::default() };
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        let _ = context.run(input, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), SCREEN);
            let lines_of = |name: &str, is_region: bool, size: egui::Vec2| {
                let district = DistrictLabel { name: name.to_string(), middle: SCREEN.center(), size, is_region };
                let ways = ways_to_write(&painter, &district, size, &choice);
                return ways.first().map(|(words, _)| return words.lines.iter().map(|(_, line)| return line.text().to_string()).collect::<Vec<_>>());
            };
            let told = |lines: &[&str]| return Some(lines.iter().map(|line| return (*line).to_string()).collect::<Vec<_>>());
            // The letters of a long coast follow its length, and still it has a name.
            for width in [46.0, 60.0, 90.0]
            {
                assert_eq!(lines_of("Pacific Ocean", true, vec2(width, 540.0)), told(&["Pacific", "Ocean", "1/62"]), "{width} wide");
            }
            assert_eq!(lines_of("Pacific Ocean", true, vec2(24.0, 540.0)), None, "a figure in the sea says nothing");
            assert_eq!(lines_of("Rancho Heights", false, vec2(30.0, 30.0)), told(&["0/3"]));
        });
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
