//! What is seen from above at every sample: how high it lies, its colour, and how it is
//! turned to the sun. The higher triangle hides the lower one.

use sa_mod_manager_world_scene::{Placed, Sky};

use crate::area::Area;
use crate::light::toward_sun;
use crate::skin::Pixels;
use crate::solid::{Corner, Look, Side, Solid};
use crate::spans::Triangle;

/// Nothing is there.
pub(crate) const NOWHERE: f32 = f32::NEG_INFINITY;

/// What lies on something else, as a road's line on the road, is let through although it
/// is this much lower.
const LYING_ON: f32 = 0.12;

/// What is this solid hides what is under it, for what comes after and for the sun.
const HIDES: f32 = 128.0;

const WHITE: f32 = 255.0;

pub(crate) struct Samples
{
    pub(crate) area: Area,
    pub(crate) heights: Vec<f32>,
    /// Red, green, blue, and how much of the sun's light falls on it.
    pub(crate) colors: Vec<[u8; 4]>,
}

/// A triangle in its place in the world.
pub(crate) struct Standing
{
    corners: [Corner; 3],
}

impl Standing
{
    pub(crate) fn new(placed: &Placed, solid: &Solid, side: &Side) -> Option<Self>
    {
        let corners = solid.corners_of(side)?.map(|corner| {
            return Corner { place: placed.in_world(corner.place), upright: placed.turned(corner.upright), ..corner };
        });
        return Some(Self { corners });
    }

    pub(crate) fn could_cover(&self, area: &Area) -> bool
    {
        return area.could_cover(self.corners.map(|corner| return [corner.place[0], corner.place[1]]));
    }

    /// The mean height, by which triangles one can see through are put in order.
    pub(crate) fn height(&self) -> f32
    {
        return self.of(|corner| return corner.place[2]).iter().sum::<f32>() / 3.0;
    }

    fn of(&self, value: impl Fn(&Corner) -> f32) -> [f32; 3]
    {
        let [first, second, third] = &self.corners;
        return [value(first), value(second), value(third)];
    }
}

/// How something of a triangle goes on along a row.
struct Run
{
    now: f32,
    each: f32,
}

impl Run
{
    fn next(&mut self) -> f32
    {
        let now = self.now;
        self.now += self.each;
        return now;
    }
}

impl Samples
{
    pub(crate) fn new(area: Area) -> Self
    {
        return Self { area, heights: vec![NOWHERE; area.points()], colors: vec![[0; 4]; area.points()] };
    }

    /// The least and the greatest height, `None` when there is nothing.
    pub(crate) fn height_range(&self) -> Option<[f32; 2]>
    {
        let heights = self.heights.iter().copied().filter(|height| return *height > NOWHERE);
        let [least, most] = heights.fold([f32::MAX, f32::MIN], |[least, most], height| return [least.min(height), most.max(height)]);
        return (least <= most).then_some([least, most]);
    }

    /// Take what `behind` has wherever there is nothing here.
    pub(crate) fn fill_from(&mut self, behind: &Self)
    {
        let own = self.heights.iter_mut().zip(&mut self.colors);
        for ((height, color), (other_height, other_color)) in own.zip(behind.heights.iter().zip(&behind.colors))
        {
            if *height <= NOWHERE
            {
                (*height, *color) = (*other_height, *other_color);
            }
        }
    }

    /// Paint one triangle. One that is open is laid over what is there by how solid it is.
    pub(crate) fn draw(&mut self, standing: &Standing, look: &Look, is_open: bool, sky: &Sky)
    {
        let flat = standing.corners.map(|corner| return self.area.point([corner.place[0], corner.place[1]]));
        let Some(triangle) = Triangle::new(flat) else
        {
            return;
        };
        let pixels = look.skin.as_ref().map(|skin| return skin.for_cover(covered(standing, &triangle) * skin.pixel_count()));
        let slope = |value: &dyn Fn(&Corner) -> f32| return triangle.slope(standing.of(value));
        let tint = look.color.map(|channel| return f32::from(channel) / WHITE);
        let height = slope(&|corner| return corner.place[2]);
        let texture = [0, 1].map(|axis: usize| return slope(&move |corner| return corner.on_texture.get(axis).copied().unwrap_or(0.0)));
        let light = [0, 1, 2, 3].map(|channel: usize| return slope(&move |corner| return corner.light.get(channel).copied().map_or(WHITE, f32::from)));
        let sun = slope(&|corner| return toward_sun(corner.upright, sky) * WHITE);
        let (heights, colors) = (&mut self.heights, &mut self.colors);
        let width = self.area.width;
        triangle.rows([width, self.area.height], |row, covered| {
            let (column, line) = (crate::area::counted(covered.start), crate::area::counted(row));
            let run = |slope: &crate::spans::Slope| return Run { now: slope.at(column, line), each: slope.right() };
            let (mut height, mut sun) = (run(&height), run(&sun));
            let [mut across, mut down] = [run(&texture[0]), run(&texture[1])];
            let [mut red, mut green, mut blue, mut solid] = [run(&light[0]), run(&light[1]), run(&light[2]), run(&light[3])];
            let start = row.saturating_mul(width);
            let place = start.saturating_add(covered.start)..start.saturating_add(covered.end);
            let (Some(heights), Some(colors)) = (heights.get_mut(place.clone()), colors.get_mut(place)) else
            {
                return;
            };
            for (there, color) in heights.iter_mut().zip(colors)
            {
                let own_height = height.next();
                let own = [red.next(), green.next(), blue.next(), solid.next()];
                let (own_sun, u, v) = (sun.next(), across.next(), down.next());
                let is_seen = if is_open { own_height + LYING_ON >= *there } else { own_height > *there };
                if !is_seen
                {
                    continue;
                }
                let texel = pixels.map_or([WHITE; 4], |pixels| return pixels.at(u, v));
                if is_open
                {
                    let cover = tint[3] * own[3] / WHITE;
                    let solid = texel[3] * cover;
                    lay_over(color, [texel[0] * tint[0] * own[0], texel[1] * tint[1] * own[1], texel[2] * tint[2] * own[2]].map(|channel| return channel * cover / WHITE), own_sun, solid / WHITE);
                    if solid > HIDES
                    {
                        *there = own_height.max(*there);
                    }
                    continue;
                }
                *there = own_height;
                *color = [texel[0] * tint[0] * own[0] / WHITE, texel[1] * tint[1] * own[1] / WHITE, texel[2] * tint[2] * own[2] / WHITE, own_sun].map(channel);
            }
        });
    }
}

/// How much of a texture, in whole textures, one point of the picture covers.
fn covered(standing: &Standing, triangle: &Triangle) -> f32
{
    let [[u0, v0], [u1, v1], [u2, v2]] = standing.corners.map(|corner| return corner.on_texture);
    let on_texture = ((u1 - u0) * (v2 - v0) - (u2 - u0) * (v1 - v0)).abs() / 2.0;
    return on_texture / triangle.area();
}

/// Lay a colour that is already dimmed by how solid it is over another.
fn lay_over(color: &mut [u8; 4], [red, green, blue]: [f32; 3], sun: f32, solid: f32)
{
    let open = 1.0 - solid.clamp(0.0, 1.0);
    let [under_red, under_green, under_blue, under_sun] = color.map(|channel| return f32::from(channel) * open);
    *color = [under_red + red, under_green + green, under_blue + blue, under_sun + sun * (1.0 - open)].map(channel);
}

pub(crate) fn channel(value: f32) -> u8
{
    // cast: allow a number outside of 0 to 255 becomes the nearer end
    return (value + 0.5) as u8;
}

/// Only how high something reaches, as the sun sees it: see [`crate::light::Shade`].
pub(crate) fn draw_height(heights: &mut [f32], area: &Area, standing: &Standing, look: &Look, is_open: bool, aside: impl Fn([f32; 3]) -> [f32; 2])
{
    let shadow = standing.corners.map(|corner| return aside(corner.place));
    if !area.could_cover(shadow)
    {
        return;
    }
    let flat = shadow.map(|place| return area.point(place));
    let Some(triangle) = Triangle::new(flat) else
    {
        return;
    };
    let pixels: Option<&Pixels> = look.skin.as_ref().filter(|_| return is_open).map(|skin| return skin.for_cover(covered(standing, &triangle) * skin.pixel_count()));
    let height = triangle.slope(standing.of(|corner| return corner.place[2]));
    let across = triangle.slope(standing.of(|corner| return corner.on_texture[0]));
    let down = triangle.slope(standing.of(|corner| return corner.on_texture[1]));
    let solid = triangle.slope(standing.of(|corner| return f32::from(corner.light[3]) * f32::from(look.color[3]) / WHITE));
    triangle.rows([area.width, area.height], |row, covered| {
        let (column, line) = (crate::area::counted(covered.start), crate::area::counted(row));
        let run = |slope: &crate::spans::Slope| return Run { now: slope.at(column, line), each: slope.right() };
        let (mut height, mut across, mut down, mut solid) = (run(&height), run(&across), run(&down), run(&solid));
        let start = row.saturating_mul(area.width);
        for there in heights.get_mut(start.saturating_add(covered.start)..start.saturating_add(covered.end)).into_iter().flatten()
        {
            let (own, u, v, cover) = (height.next(), across.next(), down.next(), solid.next());
            if own > *there && (!is_open || pixels.map_or(WHITE, |pixels| return pixels.at(u, v)[3]) * cover / WHITE > HIDES)
            {
                *there = own;
            }
        }
    });
}
