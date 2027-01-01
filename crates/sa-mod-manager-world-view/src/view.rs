//! Painting a part of the world.

use std::collections::BTreeSet;
use std::sync::Arc;

use sa_mod_manager_world_scene::{Placed, WaterFace, World};

use crate::area::Area;
use crate::light::{Shade, leaning, lit, open_sea, shadow_place, shown, through_water};
use crate::samples::{NOWHERE, Samples, Standing};
use crate::solid::Solid;
use crate::spans::Triangle;

/// What reaches from its middle less far than this, in points, is not made out, and neither
/// is its shadow.
const LEAST_REACH: f32 = 0.5;

/// Whoever has the shapes of the models, and gets them when somebody asks.
pub trait Solids
{
    /// One for each of `models`, in their order; `None` for one that has no shape. Of what
    /// else is in the world, only what reaches at least as far as `least` can be seen as well.
    fn solids(&self, models: &[u32], least: f32) -> Vec<Option<Arc<Solid>>>;
}

/// Something that stands where it is seen, with its shape.
struct Seen<'a>
{
    placed: &'a Placed,
    solid: Arc<Solid>,
}

/// Paint a part of the world: red, green and blue of every point, row by row. Each point
/// is the mean of `finer` times `finer` samples.
#[must_use]
pub fn paint(world: &World, solids: &dyn Solids, area: Area, finer: usize) -> Vec<[u8; 3]>
{
    return paint_in(world, solids, area, finer, &sa_mod_manager_world_scene::Sky::day());
}

/// The same in another light of the sky, such as another time of day.
#[must_use]
pub fn paint_in(world: &World, solids: &dyn Solids, area: Area, finer: usize, sky: &sa_mod_manager_world_scene::Sky) -> Vec<[u8; 3]>
{
    let finer = finer.max(1);
    let mut samples = Samples::new(area.finer(finer));
    let least_reach = area.step[0].min(area.step[1]) * LEAST_REACH;
    let is_near = |middle: [f32; 3], reach: f32| return reach >= least_reach && area.is_touched([middle[0], middle[1]], reach);
    draw_things(&mut samples, &standing_in(world, &world.placed, (solids, least_reach), is_near), sky);
    if samples.heights.contains(&NOWHERE)
    {
        let mut behind = Samples::new(samples.area);
        draw_things(&mut behind, &standing_in(world, &world.far, (solids, least_reach), is_near), sky);
        samples.fill_from(&behind);
    }
    let waters = waters(world, &samples.area);
    let water_range = waters.iter().copied().filter(|water| return *water > NOWHERE).fold([f32::MAX, f32::MIN], |[least, most], water| return [least.min(water), most.max(water)]);
    let shade = samples.height_range().map(|[least, most]| {
        let range = [least.max(water_range[0].min(least.max(-20.0))), most.max(water_range[1])];
        return shade_over(world, solids, &samples.area, (range, least_reach), sky);
    });
    let colors: Vec<[f32; 3]> = samples_in_light(&samples, &waters, shade.as_ref(), sky);
    return mixed(&colors, area, finer);
}

/// Everything whose ball around it `is_near` lets through, with its shape.
fn standing_in<'a>(world: &World, things: &'a [Placed], (solids, least): (&dyn Solids, f32), is_near: impl Fn([f32; 3], f32) -> bool) -> Vec<Seen<'a>>
{
    let model_of = |placed: &Placed| return world.models.get(usize::try_from(placed.model).ok()?);
    let near: Vec<&Placed> = things
        .iter()
        .filter(|placed| return model_of(placed).is_some_and(|model| return is_near(placed.in_world(model.middle), placed.reaching(model.reach))))
        .collect();
    let models: Vec<u32> = near.iter().map(|placed| return placed.model).collect::<BTreeSet<_>>().into_iter().collect();
    let shapes = solids.solids(&models, least);
    return near
        .into_iter()
        .filter_map(|placed| {
            let place = models.binary_search(&placed.model).ok()?;
            return Some(Seen { placed, solid: Arc::clone(shapes.get(place)?.as_ref()?) });
        })
        .collect();
}

/// First everything solid, then what can be seen through, the lowest first.
fn draw_things(samples: &mut Samples, seen: &[Seen<'_>], sky: &sa_mod_manager_world_scene::Sky)
{
    let mut open = Vec::new();
    for (number, thing) in seen.iter().enumerate()
    {
        let area = samples.area;
        for (side, of) in thing.solid.sides_in(|middle, reach| {
            let [x, y, _] = thing.placed.in_world(middle);
            return area.is_touched([x, y], thing.placed.reaching(reach));
        })
        {
            let Some((standing, look)) = Standing::new(thing.placed, &thing.solid, of).zip(thing.solid.look_of(of)) else
            {
                continue;
            };
            if !standing.could_cover(&samples.area)
            {
                continue;
            }
            if of.is_open
            {
                open.push((standing.height(), number, side));
                continue;
            }
            samples.draw(&standing, look, false, sky);
        }
    }
    open.sort_by(|(one, ..), (other, ..)| return one.total_cmp(other));
    for (_, number, side) in open
    {
        let Some((thing, side)) = seen.get(number).and_then(|thing| return Some((thing, thing.solid.sides.get(side)?))) else
        {
            continue;
        };
        if let Some((standing, look)) = Standing::new(thing.placed, &thing.solid, side).zip(thing.solid.look_of(side))
        {
            samples.draw(&standing, look, true, sky);
        }
    }
}

/// The shadows of everything between the sun and what is seen.
fn shade_over(world: &World, solids: &dyn Solids, area: &Area, ([least, most], least_reach): ([f32; 2], f32), sky: &sa_mod_manager_world_scene::Sky) -> Shade
{
    let mut shade = Shade::over(area, [least, most], area.step[0].min(area.step[1]), sky.toward_sun);
    let shaded = shade.area;
    let [across, down] = leaning(sky.toward_sun);
    // The shadow of a ball extends along each axis by the length of
    // (1, 0, -across) or (0, 1, -down) times its radius. Adding the
    // two slopes used to pull whole neighbouring districts into a tile.
    let longer = 1.0_f32.hypot(across.abs().max(down.abs()));
    let between = standing_in(world, &world.placed, (solids, least_reach), |middle, reach| {
        return reach >= least_reach && middle[2] + reach > least && shaded.is_touched(shadow_place(middle, sky.toward_sun), reach * longer);
    });
    for thing in &between
    {
        for (_, side) in thing.solid.sides_in(|middle, reach| {
            return shaded.is_touched(shadow_place(thing.placed.in_world(middle), sky.toward_sun), thing.placed.reaching(reach) * longer);
        })
        {
            if let Some((standing, look)) = Standing::new(thing.placed, &thing.solid, side).zip(thing.solid.look_of(side))
            {
                shade.draw(&standing, look, side.is_open);
            }
        }
    }
    return shade;
}

/// How high the water stands at every sample.
fn waters(world: &World, area: &Area) -> Vec<f32>
{
    let mut waters = vec![NOWHERE; area.points()];
    for WaterFace { corners } in &world.water
    {
        let places = corners.map(|[x, y, _]| return [x, y]);
        if !area.could_cover(places)
        {
            continue;
        }
        let Some(triangle) = Triangle::new(places.map(|place| return area.point(place))) else
        {
            continue;
        };
        let height = triangle.slope(corners.map(|[_, _, height]| return height));
        triangle.rows([area.width, area.height], |row, covered| {
            let start = row.saturating_mul(area.width);
            let line = crate::area::counted(row);
            let columns = covered.clone();
            let place = start.saturating_add(covered.start)..start.saturating_add(covered.end);
            for (column, water) in columns.zip(waters.get_mut(place).into_iter().flatten())
            {
                *water = water.max(height.at(crate::area::counted(column), line));
            }
        });
    }
    return waters;
}

fn samples_in_light(samples: &Samples, waters: &[f32], shade: Option<&Shade>, sky: &sa_mod_manager_world_scene::Sky) -> Vec<[f32; 3]>
{
    let area = &samples.area;
    let width = area.width.max(1);
    let things = samples.heights.iter().zip(&samples.colors).zip(waters).enumerate();
    return things
        .map(|(number, ((height, color), water))| {
            let is_under = *water > *height;
            if *height <= NOWHERE
            {
                return open_sea();
            }
            let [x, y] = area.place(number.checked_rem(width).unwrap_or(0), number.checked_div(width).unwrap_or(0));
            let reaches = shade.map_or(1.0, |shade| return shade.sun_at([x, y, height.max(*water)]));
            let [red, green, blue, sun] = color.map(f32::from);
            let ground = lit([red, green, blue], sun / 255.0, reaches, sky);
            return if is_under { through_water(ground, *water - *height, reaches) } else { ground };
        })
        .collect();
}

/// The mean of the samples of each point, of their brightness and not of their numbers.
fn mixed(colors: &[[f32; 3]], area: Area, finer: usize) -> Vec<[u8; 3]>
{
    let wide = area.width.saturating_mul(finer).max(1);
    let share = 1.0 / crate::area::counted(finer.saturating_mul(finer));
    let mut points = Vec::with_capacity(area.points());
    for rows in colors.chunks(wide.saturating_mul(finer))
    {
        let mut sums = vec![[0.0_f32; 3]; area.width];
        for row in rows.chunks(wide)
        {
            for (sum, group) in sums.iter_mut().zip(row.chunks(finer))
            {
                for color in group
                {
                    for (sum, channel) in sum.iter_mut().zip(color)
                    {
                        let bright = channel.min(255.0);
                        *sum += bright * bright;
                    }
                }
            }
        }
        points.extend(sums.iter().map(|sum| return sum.map(|sum| return shown((sum * share).sqrt()))));
    }
    return points;
}
