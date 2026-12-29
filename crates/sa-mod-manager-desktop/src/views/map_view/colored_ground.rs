//! The colours of the map for the ground of the world in three dimensions: they are the same,
//! and lie on streets and roofs there.

use std::sync::Arc;

use eframe::egui::{Color32, Pos2};
use sa_mod_manager_world_flight::GroundPaint;

use super::closed_areas::closed_color;
use super::ground_overlays::{UNSEEN, turf_tint};
use super::super::super::window::{AreaPart, Flown, GroundColors, MapPanelState, ShownMap};

/// A whole city is held by gangs, and is to keep its own colours: there is less of theirs
/// than on the flat map, and the lines between them say the rest.
const TURF: f32 = 0.55;
/// Half of a map can be closed, and is to keep its own colours: the edge says it.
const CLOSED: f32 = 0.10;
const UNSEEN_COVER: f32 = 0.58;
/// The lines around the areas, in metres, and how much they cover.
const TURF_LINE: (f32, f32) = (9.0, 0.75);
const CLOSED_LINE: (f32, f32) = (14.0, 0.8);

/// What is switched on, on the map and here alike.
fn colors_on(panel: &MapPanelState, map: &ShownMap) -> GroundColors
{
    let is_free = !panel.shares_shown && !panel.land_shown;
    return GroundColors {
        turf: (!panel.turf_hidden && is_free && !map.turf.is_empty()).then(|| return Arc::clone(&map.turf)),
        closed: (!panel.closed_hidden && is_free && !map.closed.is_empty()).then(|| return Arc::clone(&map.closed)),
        unseen: (panel.unseen_covered && !panel.shares_shown && !map.unseen.squares.is_empty()).then(|| return Arc::clone(&map.unseen)),
    };
}

pub(super) fn ground_paint(panel: &mut MapPanelState, map: &ShownMap, flown: &Flown) -> Option<Arc<GroundPaint>>
{
    let colors = colors_on(panel, map);
    return panel.flight.ground.of(&colors, |colors| return painted(colors, flown.bare_ground()));
}

fn share(at: Pos2) -> [f32; 2]
{
    return [at.x, at.y];
}

fn channels(color: Color32) -> [u8; 3]
{
    return [color.r(), color.g(), color.b()];
}

fn fill(ground: &mut GroundPaint, part: &AreaPart, color: Color32, cover: f32)
{
    let corner = |number: u32| return usize::try_from(number).ok().and_then(|number| return part.corners.get(number)).map(|at| return share(*at));
    for [one, two, three] in &part.triangles
    {
        if let (Some(one), Some(two), Some(three)) = (corner(*one), corner(*two), corner(*three))
        {
            ground.fill([one, two, three], channels(color), cover);
        }
    }
}

fn line(ground: &mut GroundPaint, points: &[Pos2], is_closed: bool, color: Color32, (metres, cover): (f32, f32))
{
    let next = points.iter().skip(1).chain(points.first().filter(|_| return is_closed));
    for (from, to) in points.iter().zip(next)
    {
        ground.line([share(*from), share(*to)], metres, channels(color), cover);
    }
}

fn painted(colors: &GroundColors, mut ground: GroundPaint) -> GroundPaint
{
    if let Some(unseen) = &colors.unseen
    {
        for square in &unseen.squares
        {
            let [one, two, three, four] = square.map(share);
            ground.fill([one, two, three], channels(UNSEEN), UNSEEN_COVER);
            ground.fill([one, three, four], channels(UNSEEN), UNSEEN_COVER);
        }
    }
    let turf = colors.turf.iter().flat_map(|shapes| return shapes.iter()).collect::<Vec<_>>();
    let is_all_yours = turf.iter().all(|shape| return shape.is_yours);
    let held = || return turf.iter().filter_map(|shape| return Some((shape, shape.color?)));
    for (shape, color) in held()
    {
        let tint = turf_tint(shape, is_all_yours).unwrap_or_default();
        for part in &shape.parts
        {
            fill(&mut ground, part, color, tint * TURF);
        }
    }
    // Over all of the ground, so that no neighbour covers half of a border.
    for (shape, color) in held()
    {
        for border in &shape.borders
        {
            line(&mut ground, &border.line, border.is_closed, color, TURF_LINE);
        }
    }
    for shape in colors.closed.iter().flat_map(|shapes| return shapes.iter())
    {
        for part in &shape.parts
        {
            // Over the blue of what nobody has been to it would turn grey, so there its edge says it.
            if colors.unseen.is_none()
            {
                fill(&mut ground, part, closed_color(&shape.area), CLOSED);
            }
            line(&mut ground, &part.corners, true, closed_color(&shape.area), CLOSED_LINE);
        }
    }
    return ground;
}
