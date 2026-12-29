//! The light of the sun and of the sky, the shadows, and the water.

use std::sync::LazyLock;

use crate::area::Area;
use crate::samples::{NOWHERE, Standing, channel, draw_height};
use crate::solid::{Look, along};

/// The game's textures are made for its own bright light, so what lies between black and
/// white is lifted a little.
const LIFT: f32 = 0.84;
const GAIN: f32 = 1.05;
/// How many steps each of the 256 brightnesses is looked up in.
const FINER: usize = 4;

/// Where the sun stands: to the upper left, as whoever draws a map has it, so that hills
/// look like hills and not like hollows.
const SUN: [f32; 3] = [-0.342, 0.326, 0.881];

/// What a surface that looks straight up gets, together a little more than its own colour.
const SUNLIGHT: [f32; 3] = [0.92, 0.84, 0.70];
const SKYLIGHT: [f32; 3] = [0.58, 0.64, 0.73];

/// The light the game's makers painted onto the corners is this much of the whole; it is
/// far darker than daylight, because the game adds its own to it.
const PAINTED: [f32; 2] = [0.42, 0.66];

/// How deep one has to go until a third of the light is left, for each colour.
const CLEAR: [f32; 3] = [1.6, 2.7, 3.4];
/// The colour of water that has no ground.
const DEEP: [f32; 3] = [17.0, 46.0, 66.0];

/// Closer than this a surface throws no shadow onto itself.
const OWN_SHADOW: f32 = 0.10;

const WHITE: f32 = 255.0;

/// How much of the sun's light falls on a surface that looks this way.
pub(crate) fn toward_sun(upright: [f32; 3]) -> f32
{
    return along(upright, SUN).max(0.0);
}

/// Where the shadow of a place falls at height zero. Everything on one ray of the sun
/// falls onto the same place.
pub(crate) fn shadow_place([x, y, z]: [f32; 3]) -> [f32; 2]
{
    let [aside, ahead] = leaning();
    return [x - z * aside, y - z * ahead];
}

/// How far a shadow falls for each metre of height, along both sides of the map.
pub(crate) fn leaning() -> [f32; 2]
{
    let [x, y, z] = SUN;
    return [x / z, y / z];
}

/// The world as the sun sees it: the highest thing on each of its rays.
pub(crate) struct Shade
{
    pub(crate) area: Area,
    heights: Vec<f32>,
}

impl Shade
{
    /// The shade over everything of `area` between the two heights.
    pub(crate) fn over(area: &Area, [least, most]: [f32; 2], step: f32) -> Self
    {
        let [[left, near], [right, far]] = area.bounds();
        let corners = [[left, near, least], [right, far, least], [left, near, most], [right, far, most]].map(shadow_place);
        let [mut least, mut most] = [[f32::MAX; 2], [f32::MIN; 2]];
        for [x, y] in corners
        {
            least = [least[0].min(x), least[1].min(y)];
            most = [most[0].max(x), most[1].max(y)];
        }
        let [left, far] = [least[0] - 2.0 * step, most[1] + 2.0 * step];
        // cast: allow a part of the world is some thousand points wide
        let points = |length: f32| return (length / step).ceil() as usize;
        let area = Area { left, far, step: [step; 2], width: points(most[0] - left).saturating_add(3), height: points(far - least[1]).saturating_add(3) };
        return Self { area, heights: vec![NOWHERE; area.points()] };
    }

    pub(crate) fn draw(&mut self, standing: &Standing, look: &Look, is_open: bool)
    {
        draw_height(&mut self.heights, &self.area, standing, look, is_open, shadow_place);
    }

    /// How much of the sun reaches a place, from none to all of it.
    pub(crate) fn sun_at(&self, place: [f32; 3]) -> f32
    {
        let [x, y] = self.area.point(shadow_place(place));
        let (column, row) = ((x - 0.5).floor(), (y - 0.5).floor());
        let (right, below) = (x - 0.5 - column, y - 0.5 - row);
        let reach = place[2] + OWN_SHADOW + 1.5 * self.area.step[0];
        // cast: allow what lies outside of the shade is none of its points and gets the sun
        let (column, row) = (column.max(0.0) as usize, row.max(0.0) as usize);
        let start = row.saturating_mul(self.area.width).saturating_add(column);
        let lit = |offset: usize| {
            let height = self.heights.get(start.saturating_add(offset)).copied().unwrap_or(NOWHERE);
            return if height > reach { 0.0 } else { 1.0 };
        };
        let next = self.area.width;
        let [upper_left, upper_right, lower_left, lower_right] = [0, 1, next, next.saturating_add(1)].map(lit);
        let upper = upper_left + (upper_right - upper_left) * right;
        let lower = lower_left + (lower_right - lower_left) * right;
        return upper + (lower - upper) * below;
    }
}

/// The colour of a surface in the light that falls on it. `sun` is how much of the sun's
/// light its slant lets it have, and `reaches` how much of that no shadow takes away.
pub(crate) fn lit([red, green, blue]: [f32; 3], sun: f32, reaches: f32) -> [f32; 3]
{
    let direct = sun * reaches;
    let [sun_red, sun_green, sun_blue] = SUNLIGHT;
    let [sky_red, sky_green, sky_blue] = SKYLIGHT;
    return [red * (sky_red + sun_red * direct), green * (sky_green + sun_green * direct), blue * (sky_blue + sun_blue * direct)];
}

/// The light painted onto a corner, as much of it as is used.
pub(crate) fn painted([red, green, blue, solid]: [u8; 4]) -> [u8; 4]
{
    let [least, more] = PAINTED;
    let part = |own: u8| return channel((least * WHITE + more * f32::from(own)).min(WHITE));
    return [part(red), part(green), part(blue), solid];
}

/// What is seen of the ground through water of this depth.
pub(crate) fn through_water([red, green, blue]: [f32; 3], depth: f32, reaches: f32) -> [f32; 3]
{
    let shine = 0.72 + 0.28 * reaches;
    let part = |ground: f32, clear: f32, deep: f32| {
        let left = (-depth / clear).exp();
        // Shallow water takes on more of the sky's colour than deep water does.
        return ground * left * 0.92 + deep * (1.0 - left) * shine * (1.0 + 0.9 * (-depth / 4.0).exp());
    };
    let ([a, b, c], [p, q, r]) = (CLEAR, DEEP);
    return [part(red, a, p), part(green, b, q), part(blue, c, r)];
}

/// A brightness as it is shown.
pub(crate) fn shown(brightness: f32) -> u8
{
    static LIFTED: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let steps = 0..=FINER.saturating_mul(255);
        return steps.map(|step| return channel((crate::area::counted(step) / crate::area::counted(FINER) / WHITE).powf(LIFT) * GAIN * WHITE)).collect();
    });
    // cast: allow a brightness lies between 0 and 255
    let step = (brightness * crate::area::counted(FINER)) as usize;
    return LIFTED.get(step).copied().unwrap_or(u8::MAX);
}

/// The open sea, where there is no ground at all.
pub(crate) fn open_sea() -> [f32; 3]
{
    return DEEP;
}
