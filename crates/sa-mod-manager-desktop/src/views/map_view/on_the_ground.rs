//! Lines that lie on the ground of the world in three dimensions: the planned route, and the
//! edges of the places that are picked.

use eframe::egui::{self, Color32, Pos2, Stroke};

use super::flight_canvas::{Sight, away};
use super::route_line::{LINE_COLOR, LINE_WIDTH, NEXT_WIDTH, SHADE, draw_arrows, strength_of};
use super::super::super::window::{MapRoute, OutlinedArea, ShownMap};

/// A line follows the ground in steps of this many metres, and in longer ones far away.
const STEP: f32 = 14.0;
const MOST_STEPS: f32 = 200.0;
/// It lies this much above the ground, so that it is not in it.
const ABOVE: f32 = 1.2;
/// So many places before and behind one say together how high it lies.
const BESIDE: usize = 3;
/// A road goes up or down by so many metres at once, and by this much for each metre of way.
const CLIMBS_AT_ONCE: f32 = 1.2;
const STEEPEST: f32 = 0.25;
const EDGE: Color32 = Color32::from_rgba_premultiplied(8, 14, 24, 170);

/// The heights along a line without what only stands beside it: a lamp or the edge of a roof
/// is not where the line lies. Each is the middle one of those around it.
fn even(heights: &[f32]) -> Vec<f32>
{
    return (0..heights.len())
        .map(|at| {
            let mut around: Vec<f32> = heights.iter().skip(at.saturating_sub(BESIDE)).take(at.min(BESIDE).saturating_add(BESIDE).saturating_add(1)).copied().collect();
            around.sort_by(f32::total_cmp);
            return around.get(around.len() / 2).copied().unwrap_or_default();
        })
        .collect();
}

/// The heights of a road that begins at the height `from`: at each place the top of what is
/// there and the lowest ground around it are known, and how far it is from the place before.
/// A road climbs slowly, onto a bridge as well, so what rises at once is a roof or a tree over
/// it, and what is below a bridge is not where it leads.
fn of_road(from: f32, places: impl Iterator<Item = ([f32; 2], f32)>) -> Vec<f32>
{
    let (mut height, mut hidden) = (from, 0.0);
    return places
        .map(|([top, lowest], way)| {
            hidden += way;
            let most = CLIMBS_AT_ONCE + STEEPEST * hidden;
            // Where nothing is over it the top is the road itself.
            let near = [top, lowest].into_iter().find(|other| return (other - height).abs() <= most);
            if let Some(near) = near
            {
                (height, hidden) = (near, 0.0);
            }
            return height;
        })
        .collect();
}

/// The parts of a line over the ground that are in front of the camera. `places` are on the
/// map, 0 to 1 on both axes.
fn on_screen(sight: &Sight<'_>, places: impl Iterator<Item = Pos2>) -> Vec<Vec<Pos2>>
{
    let line = stepped(sight, places);
    let heights = even(&line.iter().map(|[_, _, height]| return *height).collect::<Vec<_>>());
    return seen_parts(sight, &line, &heights);
}

/// A line over the ground in small steps, with the top of what is there.
fn stepped(sight: &Sight<'_>, places: impl Iterator<Item = Pos2>) -> Vec<[f32; 3]>
{
    let mut line: Vec<[f32; 3]> = Vec::new();
    let mut before: Option<Pos2> = None;
    let mut add = |place: Pos2| line.push(sight.flown.on_top(place));
    let sides = sight.flown.sides();
    for place in places
    {
        if let Some(before) = before
        {
            let way = away(before, place);
            let long = (way.x * sides.x).hypot(way.y * sides.y);
            // cast: allow the number is small and whole
            let steps = (long / (STEP + sight.camera.distance * 0.01)).ceil().clamp(1.0, MOST_STEPS) as u8;
            for step in 1..steps
            {
                add(before.lerp(place, f32::from(step) / f32::from(steps)));
            }
        }
        add(place);
        before = Some(place);
    }
    return line;
}

fn seen_parts(sight: &Sight<'_>, line: &[[f32; 3]], heights: &[f32]) -> Vec<Vec<Pos2>>
{
    let mut parts: Vec<Vec<Pos2>> = vec![Vec::new()];
    for ([x, y, _], height) in line.iter().zip(heights)
    {
        match (sight.on_screen([*x, *y, height + ABOVE]), parts.last_mut())
        {
            (Some(point), Some(part)) => part.push(point),
            (None, Some(part)) if !part.is_empty() => parts.push(Vec::new()),
            _ => {}
        }
    }
    parts.retain(|part| return part.len() > 1);
    return parts;
}

/// The way to so many of the stops that are left, the next one over the later ones.
pub(super) fn draw_route_on_ground(painter: &egui::Painter, map: &ShownMap, (route, most): (&MapRoute, usize), sight: &Sight<'_>)
{
    let mut height = None;
    let mut legs: Vec<Vec<Vec<Pos2>>> = Vec::new();
    for leg in route.ahead().iter().take(most)
    {
        let line = stepped(sight, leg.line.iter().filter_map(|world| return map.place_of(*world)));
        let from = height.or_else(|| return line.first().map(|[x, y, _]| return sight.flown.street([*x, *y]))).unwrap_or_default();
        let ways = std::iter::once(0.0).chain(line.windows(2).map(|two| return if let [one, other] = two { (other[0] - one[0]).hypot(other[1] - one[1]) } else { 0.0 }));
        let heights = of_road(from, line.iter().zip(ways).map(|([x, y, top], way)| return ([*top, sight.flown.street([*x, *y])], way)));
        height = heights.last().copied().or(height);
        legs.push(seen_parts(sight, &line, &heights));
    }
    for (index, parts) in legs.into_iter().enumerate().rev()
    {
        let (strength, width) = if index == 0 { (1.0, NEXT_WIDTH) } else { (strength_of(index), LINE_WIDTH) };
        for part in parts
        {
            // Its parts are not those of the road any more, so all of it is one line.
            painter.add(egui::Shape::line(part.clone(), Stroke::new(width + 2.0, SHADE.gamma_multiply(strength))));
            painter.add(egui::Shape::line(part.clone(), Stroke::new(width, LINE_COLOR.gamma_multiply(strength))));
            if index == 0
            {
                draw_arrows(painter, &part, 1.0);
            }
        }
    }
}

pub(super) fn draw_outlines_on_ground(painter: &egui::Painter, picked: &[OutlinedArea], sight: &Sight<'_>)
{
    for area in picked
    {
        for part in area.lines.iter().flat_map(|line| return on_screen(sight, line.iter().copied()))
        {
            painter.add(egui::Shape::line(part.clone(), Stroke::new(5.0_f32, EDGE)));
            painter.add(egui::Shape::line(part, Stroke::new(2.5_f32, Color32::WHITE)));
        }
    }
}

/// The place whose ground the pointer is on, with a finer line than one that is picked.
pub(super) fn draw_pointed_on_ground(painter: &egui::Painter, map: &ShownMap, pointed: Option<&str>, sight: &Sight<'_>)
{
    let area = pointed.and_then(|name| return map.boundaries().iter().find(|area| return area.name == name));
    for part in area.iter().flat_map(|area| return &area.lines).flat_map(|line| return on_screen(sight, line.iter().copied()))
    {
        painter.add(egui::Shape::line(part.clone(), Stroke::new(4.0_f32, EDGE)));
        painter.add(egui::Shape::line(part, Stroke::new(1.6_f32, Color32::WHITE)));
    }
}

#[cfg(test)]
mod tests
{
    use super::{even, of_road};

    #[test]
    fn a_road_goes_on_below_a_roof_and_leads_over_a_bridge()
    {
        let steps = |heights: &[[f32; 2]]| return of_road(10.0, heights.iter().map(|both| return (*both, 14.0)));
        // Under a roof only the lowest ground around says where the road is.
        assert_eq!(steps(&[[10.0, 10.0], [42.0, 10.0], [42.0, 11.0], [11.0, 11.0]]), [10.0, 10.0, 11.0, 11.0]);
        // A bridge rises slowly, and the river stays below.
        assert_eq!(steps(&[[12.0, 9.0], [16.0, 0.0], [20.0, 0.0], [20.0, 0.0]]), [12.0, 16.0, 20.0, 20.0]);
        // Below something wide it stays as it was.
        assert_eq!(steps(&[[60.0, 60.0], [60.0, 60.0], [10.0, 10.0]]), [10.0, 10.0, 10.0]);
        // After a long way a mountain is one.
        assert_eq!(steps(&[[60.0, 60.0]; 16]).last(), Some(&60.0));
    }

    #[test]
    fn a_line_goes_on_below_a_lamp_and_climbs_a_hill()
    {
        assert_eq!(even(&[5.0, 5.0, 30.0, 5.0, 5.0, 5.0]), [5.0; 6]);
        let hill: Vec<f32> = (0_u8..20).map(f32::from).collect();
        assert_eq!(even(&hill).get(4..16), hill.get(4..16));
        assert!(even(&[]).is_empty());
    }
}
