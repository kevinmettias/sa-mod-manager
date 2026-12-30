//! How much is done in each district, as a shade over its ground: from a dark green
//! where nothing is to a bright one where everything is. It counts what the list
//! shows. From afar the shades stand for the markers; closer, where a district has
//! room for them, the markers come back and the shade makes way.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rangef, Rect, Stroke, pos2, vec2};
use std::collections::BTreeMap;
use std::sync::Arc;
use super::super::motion::time_for;
use super::area_boundary::{done_in_places, draw_ground, lines_of};
use super::closed_line::closed_line;
use super::hover_card::named_and_more;
use super::lettering::Figure;
use super::painted_sign::PaintedSign;
use super::view_controls::OVERLAY_MARGIN;
use super::super::compact_text::as_sentence;
use super::super::hint::Said;
use super::super::hints;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, OutlinedArea, ShownMap};
use crate::capabilities::world_map::{MapMarker, MarkerState};

/// Nothing done, less than a quarter, a half and three quarters, less than all, and
/// all. One hue, each step as much brighter than the one before.
const STEPS: [Color32; 6] = [
    Color32::from_rgb(45, 67, 54),
    Color32::from_rgb(47, 101, 72),
    Color32::from_rgb(48, 132, 90),
    Color32::from_rgb(51, 163, 109),
    Color32::from_rgb(60, 195, 131),
    Color32::from_rgb(78, 235, 159),
];

/// Over a district that has nothing of it, which would show the shade of its city.
const NOTHING_HERE: Color32 = Color32::from_rgb(36, 41, 50);

/// How dense a shade is from afar and up close, where the streets are looked for.
const DENSITY: [f32; 2] = [0.8, 0.16];

/// What lies over all of the map from afar, so that no colour of its own is taken for
/// a shade.
const VEIL: Color32 = Color32::from_rgb(10, 14, 20);
const VEIL_DENSITY: f32 = 0.62;

/// Between two shades, and round the one that the pointer is on.
const BETWEEN: Stroke = Stroke { width: 1.4, color: Color32::from_rgba_premultiplied(8, 11, 16, 215) };
const POINTED: Stroke = Stroke { width: 2.4, color: Color32::WHITE };

/// How large a part of the canvas a district is across, about, where the markers begin
/// to come back, and where they are all there.
const FROM_AFAR: f32 = 0.18;
const UP_CLOSE: f32 = 0.36;

/// A piece of ground smaller than this on the screen gets no line: it would be a dot.
const SMALLEST_LINED: f32 = 6.0;

/// How much of the shades has made way before the first marker is seen: both at once
/// are neither.
const SHADES_FIRST: f32 = 0.4;

/// How long the view takes to come and go, in seconds.
const COMING: f32 = 0.25;

/// So many kinds are named of what is left at a place.
const KINDS_NAMED: usize = 3;

const LEGEND_HEIGHT: f32 = 28.0;
const LEGEND_GAP: f32 = 10.0;
const SWATCH: egui::Vec2 = vec2(22.0, 10.0);
const SWATCH_GAP: f32 = 2.0;

/// How many there are at a place, and how many of them are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Share
{
    done: usize,
    all: usize,
}

impl Share
{
    fn add(&mut self, is_done: bool)
    {
        self.all = self.all.saturating_add(1);
        self.done = self.done.saturating_add(usize::from(is_done));
    }

    /// Which step of the scale it is.
    fn step(self) -> usize
    {
        if self.done == 0
        {
            return 0;
        }
        if self.done >= self.all
        {
            return STEPS.len().saturating_sub(1);
        }
        return self.done.saturating_mul(4).checked_div(self.all).unwrap_or(0).saturating_add(1);
    }

    fn color(self) -> Color32
    {
        return STEPS.get(self.step()).copied().unwrap_or_default();
    }
}

/// Whether a marker counts here: one whose state the save tells.
fn is_done(marker: &MapMarker) -> Option<bool>
{
    return match marker.state
    {
        MarkerState::Done => Some(true),
        MarkerState::Missing => Some(false),
        MarkerState::Unknown => None,
    };
}

/// The shades in this frame.
#[derive(Default)]
pub(super) struct DistrictShares
{
    /// How far the view has come, and how much of it has made way for the markers.
    /// Both are 0 to 1.
    out: f32,
    near: f32,
    /// By the name of the smallest place that a marker is in.
    in_place: BTreeMap<String, Share>,
    /// What is written under the names: that of a city counts all of its districts.
    pub(super) figures: BTreeMap<String, Figure>,
}

impl DistrictShares
{
    pub(super) fn follow(context: &egui::Context, panel: &MapPanelState, map: &ShownMap, (placed, canvas): (Rect, Rect)) -> Self
    {
        let out = context.animate_bool_with_time(egui::Id::new("map_district_shares"), panel.shares_shown, time_for(context, COMING));
        if out <= 0.0
        {
            return Self::default();
        }
        let mut shares = Self { out, ..Self::of(panel, map) };
        shares.near = shares.closeness(map, placed, canvas);
        return shares;
    }

    /// Whether the shades are on the map at all and the legend has to be laid out.
    pub(super) fn is_shown(&self) -> bool
    {
        return self.out > 0.0;
    }

    fn of(panel: &MapPanelState, map: &ShownMap) -> Self
    {
        let mut in_place: BTreeMap<String, Share> = BTreeMap::new();
        let mut whole: BTreeMap<String, Share> = BTreeMap::new();
        for marker in map.model.markers.iter().filter(|marker| return panel.counts(map, marker))
        {
            let Some((done, place)) = is_done(marker).zip(marker.area.as_ref()) else
            {
                continue;
            };
            in_place.entry(place.clone()).or_default().add(done);
            for name in [Some(place), marker.region.as_ref().filter(|region| return *region != place)].into_iter().flatten()
            {
                whole.entry(name.clone()).or_default().add(done);
            }
        }
        let figures = whole.into_iter().map(|(name, share)| {
            // Without its name, that of a city would be taken for the district under it.
            let is_of_ground = in_place.get(&name) == Some(&share);
            return (name, Figure { words: format!("{}/{}", share.done, share.all), is_of_ground });
        });
        let figures = figures.collect();
        return Self { in_place, figures, ..Self::default() };
    }

    /// How close the map is, by how large a district is where the canvas shows one.
    fn closeness(&self, map: &ShownMap, placed: Rect, canvas: Rect) -> f32
    {
        let mut seen = 0.0;
        let mut sides = 0.0;
        for area in map.boundaries().iter().filter(|area| return !area.is_region)
        {
            let part = area.part();
            let on_screen = Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
            let in_sight = on_screen.intersect(canvas);
            if in_sight.is_positive()
            {
                seen += in_sight.area();
                sides += in_sight.area() * on_screen.area().sqrt();
            }
        }
        if seen <= 0.0
        {
            return 0.0;
        }
        let part = egui::remap_clamp(sides / seen / canvas.size().min_elem().max(1.0), FROM_AFAR..=UP_CLOSE, 0.0..=1.0);
        return part * part * (3.0 - 2.0 * part);
    }

    /// How visible the markers are beside it.
    pub(super) fn marks_seen(&self) -> f32
    {
        return 1.0 - self.out * (1.0 - egui::remap_clamp(self.near, SHADES_FIRST..=1.0, 0.0..=1.0));
    }

    /// Whether it stands for the markers, and the ground is what is pointed at.
    pub(super) fn is_instead_of_marks(&self) -> bool
    {
        return self.marks_seen() < 0.5;
    }

    pub(super) fn draw(&self, painter: &egui::Painter, map: &ShownMap, placed: Rect, pointed: Option<&str>)
    {
        if self.out <= 0.0
        {
            return;
        }
        painter.rect_filled(painter.clip_rect(), 0.0, VEIL.gamma_multiply(VEIL_DENSITY * self.out * (1.0 - self.near)));
        let density = egui::lerp(DENSITY[0]..=DENSITY[1], self.near) * self.out;
        let shaded = self.shades(map);
        for (area, color) in &shaded
        {
            draw_ground(painter, area, placed, color.gamma_multiply(density));
        }
        let outline = |area: &OutlinedArea, stroke: Stroke| {
            let stroke = Stroke::new(stroke.width, stroke.color.gamma_multiply(self.out));
            let lines = lines_of(painter, area, placed).filter(|line| return Rect::from_points(line).size().max_elem() >= SMALLEST_LINED);
            painter.extend(lines.map(|line| return closed_line(&line, stroke)));
        };
        for (area, _) in &shaded
        {
            outline(area, BETWEEN);
        }
        if let Some((area, _)) = shaded.iter().find(|(area, _)| return pointed == Some(area.name.as_str()))
        {
            outline(area, Stroke::new(POINTED.width + 3.0, BETWEEN.color));
            outline(area, POINTED);
        }
    }

    /// The places that have a shade, each with its own, in the order in which they are painted.
    /// There are none while the view is not shown.
    pub(super) fn shades<'m>(&self, map: &'m ShownMap) -> Vec<(&'m OutlinedArea, Color32)>
    {
        if self.out <= 0.0
        {
            return Vec::new();
        }
        // A county lies below the villages in it.
        let of_kind = |is_region: bool| return map.boundaries().iter().filter(move |area| return area.is_region == is_region);
        return of_kind(true)
            .chain(of_kind(false))
            .map(|area| return (area, self.in_place.get(&area.name).copied()))
            .filter(|(area, share)| return share.is_some() || self.lies_on_a_shade(map, area))
            .map(|(area, share)| return (area, share.map_or(NOTHING_HERE, Share::color)))
            .collect();
    }

    /// Whether the shade of a city would show on a district that has nothing.
    fn lies_on_a_shade(&self, map: &ShownMap, area: &OutlinedArea) -> bool
    {
        let within = area.pieces.first().map(|corners| return Rect::from_points(corners).center());
        let city = within.and_then(|place| return map.world_at(place)).and_then(|world| return map.model.region_at(world));
        return !area.is_region && city.is_some_and(|city| return self.in_place.contains_key(city));
    }

    /// What is said about the name of a place, which takes this room: how much is done
    /// there, counted as the figure under the name is where there is one.
    pub(super) fn sign_of_name(&self, map: &ShownMap, (name, room): (&str, Rect)) -> PaintedSign
    {
        let done = self.figures.get(name).map_or_else(
            || return as_sentence(&done_in_places(map, &[name])),
            |figure| return format!("{} done, counting what the list shows", figure.words),
        );
        return PaintedSign::new(room, Said::from(&hints::map::DISTRICT_NAME).named(name.to_string()).now(done));
    }

    /// What is said of the place under the pointer: its shade, how much is done there and
    /// what is left the most of. `None` while the view is not shown.
    pub(super) fn told(&self, panel: &MapPanelState, map: &ShownMap, place: Option<&str>) -> Option<(Option<Color32>, String)>
    {
        if self.out <= 0.0
        {
            return None;
        }
        let name = place?;
        let Some(share) = self.in_place.get(name) else
        {
            return Some((None, "Nothing of it lies here".to_string()));
        };
        if share.done >= share.all
        {
            return Some((Some(share.color()), format!("All {} done", share.all)));
        }
        let mut left: BTreeMap<&str, usize> = BTreeMap::new();
        let here = map.model.markers.iter().filter(|marker| return marker.area.as_deref() == Some(name) && panel.counts(map, marker));
        for marker in here.filter(|marker| return is_done(marker) == Some(false))
        {
            let count = left.entry(map.category_name(&marker.category)).or_default();
            *count = count.saturating_add(1);
        }
        let mut left: Vec<(&str, usize)> = left.into_iter().collect();
        left.sort_by_key(|(_, count)| return std::cmp::Reverse(*count));
        let (named, unnamed) = named_and_more(left.len(), KINDS_NAMED);
        let mut kinds: Vec<String> = left.iter().take(named).map(|(name, count)| return format!("{name} {count}")).collect();
        if unnamed > 0
        {
            kinds.push(format!("{unnamed} other kinds"));
        }
        return Some((Some(share.color()), format!("{} of {} done. Left: {}", share.done, share.all, kinds.join(", "))));
    }
}

/// What the shades stand for, on a plate at the foot of the map.
pub(super) struct SharesLegend
{
    pub(super) plate: Rect,
    /// What is counted, and the words at both ends of the scale.
    title: Option<Arc<egui::Galley>>,
    ends: [Arc<egui::Galley>; 2],
    presence: f32,
}

impl SharesLegend
{
    /// Lay it out, standing on `floor`, without its title where the map is narrow.
    pub(super) fn of(
        ui: &egui::Ui,
        painter: &egui::Painter,
        (shares, title): (&DistrictShares, String),
        floor: f32,
        seen_at: impl FnOnce(Rangef) -> Rangef,
    ) -> Option<Self>
    {
        if shares.out <= 0.0
        {
            return None;
        }
        let small = |text: &str| return painter.layout_no_wrap(text.to_string(), FontId::proportional(theme::SMALL_SIZE), colors(ui).muted);
        let title = painter.layout_no_wrap(title, theme::strong_font(ui.style(), theme::SMALL_SIZE), colors(ui).text);
        let ends = [small("none done"), small("all done")];
        // cast: allow the scale has six steps
        let scale = STEPS.len() as f32 * (SWATCH.x + SWATCH_GAP) - SWATCH_GAP;
        let narrow = ends.iter().map(|words| return words.size().x + LEGEND_GAP).sum::<f32>() + scale + 2.0 * LEGEND_GAP;
        let whole = narrow + title.size().x + 1.5 * LEGEND_GAP;
        let height = Rangef::new(floor - OVERLAY_MARGIN - LEGEND_HEIGHT, floor - OVERLAY_MARGIN);
        let seen = seen_at(height);
        let (width, title) = if whole <= seen.span() { (whole, Some(title)) } else { (narrow, None) };
        if width > seen.span()
        {
            return None;
        }
        let across = ui.ctx().animate_value_with_time(ui.id().with("shares_legend_middle"), seen.center(), ui.style().animation_time);
        let plate = Rect::from_center_size(pos2(across, height.center()), vec2(width, LEGEND_HEIGHT));
        return Some(Self { plate, title, ends, presence: shares.out });
    }

    pub(super) fn draw(self, ui: &egui::Ui, painter: &egui::Painter)
    {
        let mut painter = painter.clone();
        painter.multiply_opacity(self.presence);
        let colors = colors(ui);
        painter.rect(self.plate, CornerRadius::same(theme::CARD_CORNER), colors.surface, Stroke::new(1.0_f32, colors.line), egui::StrokeKind::Inside);
        let middle = self.plate.center().y;
        let mut left = self.plate.left() + LEGEND_GAP;
        let write = |left: &mut f32, words: Arc<egui::Galley>, gap: f32| {
            let size = words.size();
            painter.galley(pos2(*left, middle - size.y / 2.0), words, colors.text);
            *left += size.x + gap;
        };
        if let Some(title) = self.title
        {
            write(&mut left, title, 1.5 * LEGEND_GAP);
        }
        let [none, all] = self.ends;
        write(&mut left, none, LEGEND_GAP);
        for color in STEPS
        {
            let swatch = Rect::from_min_size(pos2(left, middle - SWATCH.y / 2.0), SWATCH);
            // On the light theme the brightest step needs an edge.
            painter.rect(swatch, CornerRadius::same(2), color, Stroke::new(1.0_f32, Color32::from_black_alpha(70)), egui::StrokeKind::Inside);
            left += SWATCH.x + SWATCH_GAP;
        }
        left += LEGEND_GAP - SWATCH_GAP;
        write(&mut left, all, 0.0);
    }
}

/// The district whose ground a point of the picture is on.
pub(super) fn shaded_ground<'m>(map: &'m ShownMap, shares: &DistrictShares, point: Pos2) -> Option<&'m str>
{
    let name = map.model.district_at(map.world_at(point)?)?;
    return shares.in_place.contains_key(name).then_some(name);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn a_step_is_a_quarter_and_none_and_all_have_their_own()
    {
        let steps = [(0, 9), (1, 9), (2, 8), (4, 8), (7, 8), (8, 8)].map(|(done, all)| return Share { done, all }.step());
        assert_eq!(steps, [0, 1, 2, 3, 4, 5]);
        assert_eq!(Share { done: 0, all: 0 }.step(), 0);
    }

    #[test]
    fn each_step_is_brighter_than_the_one_before()
    {
        let brightness = STEPS.map(|color| return u32::from(color.r()) * 2 + u32::from(color.g()) * 7 + u32::from(color.b()));
        assert!(brightness.iter().zip(brightness.iter().skip(1)).all(|(one, next)| return next > one));
    }

    /// The sample with its two tags in one quarter of a city, and a jump beside it.
    fn with_areas() -> ShownMap
    {
        let mut map = sample_map();
        for (marker, area) in map.model.markers.iter_mut().zip(["Docks", "Docks", "Hills", "City"])
        {
            (marker.area, marker.region) = (Some(area.to_string()), Some("City".to_string()));
        }
        return map;
    }

    #[test]
    fn it_counts_what_the_list_shows_whatever_is_done_of_it()
    {
        let map = with_areas();
        let mut panel = MapPanelState::default();
        panel.only_missing = true;
        let shares = DistrictShares::of(&panel, &map);
        assert_eq!(shares.in_place.get("Docks"), Some(&Share { done: 1, all: 2 }), "one that is done counts though the map hides it");
        assert_eq!(shares.in_place.get("Hills"), None, "the save does not tell of that jump");
        let figure = |shares: &DistrictShares, place: &str| return shares.figures.get(place).map(|figure| return (figure.words.clone(), figure.is_of_ground));
        assert_eq!(figure(&shares, "City"), Some(("1/3".to_string(), false)), "it counts its districts too");
        assert_eq!(figure(&shares, "Docks"), Some(("1/2".to_string(), true)));
        panel.hidden_categories.insert("tags".to_string());
        let shares = DistrictShares::of(&panel, &map);
        assert_eq!(shares.in_place.get("Docks"), None);
        assert_eq!(figure(&shares, "City"), Some(("0/1".to_string(), true)));
    }

    #[test]
    fn the_place_under_the_pointer_says_what_is_left()
    {
        let map = with_areas();
        let panel = MapPanelState::default();
        let shares = DistrictShares { out: 1.0, ..DistrictShares::of(&panel, &map) };
        let told = |place: &str| return shares.told(&panel, &map, Some(place)).map(|(_, words)| return words);
        assert_eq!(told("Docks").as_deref(), Some("1 of 2 done. Left: tags 1"));
        assert_eq!(told("Sea").as_deref(), Some("Nothing of it lies here"));
        assert!(DistrictShares::of(&panel, &map).told(&panel, &map, Some("Docks")).is_none(), "the view is not shown");
    }

    #[test]
    fn the_shades_stand_for_the_markers_until_the_map_is_close()
    {
        let seen = |near: f32| return DistrictShares { out: 1.0, near, ..DistrictShares::default() };
        assert!(seen(0.0).is_instead_of_marks() && seen(0.0).marks_seen() <= 0.0);
        assert!(seen(SHADES_FIRST).marks_seen() <= 0.0, "the shades go first");
        assert!(!seen(1.0).is_instead_of_marks());
        assert!((DistrictShares::default().marks_seen() - 1.0).abs() < f32::EPSILON);
    }
}
