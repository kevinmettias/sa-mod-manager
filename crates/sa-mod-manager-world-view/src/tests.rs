use std::sync::Arc;

use sa_mod_manager_world_scene::{Face, Model, PackedTexture, PixelForm, Placed, Shape, Surface, WaterFace, World};

use super::*;

const UPRIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const RED: [u8; 4] = [200, 30, 30, 255];
const GREEN: [u8; 4] = [30, 200, 30, 255];

#[test]
fn skipping_a_run_of_faces_preserves_the_indices_of_the_open_ones()
{
    let mut shape = Shape {
        places: vec![[50.0, 50.0, 0.0], [51.0, 50.0, 0.0], [50.0, 51.0, 0.0],
                     [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        faces: vec![Face { corners: [0, 1, 2], surface: 0 }; 64],
        light: vec![[255; 4]; 6],
        on_texture: vec![[0.0; 2]; 6],
        surfaces: vec![Surface { color: RED, ..Surface::default() }],
        ..Shape::default()
    };
    shape.faces.push(Face { corners: [3, 4, 5], surface: 0 });
    let solid = Solid::new(&shape, vec![Look { skin: None, color: [255, 255, 255, 128] }]);
    let kept: Vec<_> = solid.sides_in(|[x, y, _], reach| return AREA.is_touched([x, y], reach))
        .map(|(number, face)| return (number, face.is_open)).collect();
    assert_eq!(kept, [(64, true)]);
}

#[test]
fn only_faces_wholly_past_an_edge_can_be_skipped()
{
    let area = Area { left: -6.0, far: -1.0, step: [2.0, 0.5], width: 3, height: 8 };
    assert!(area.could_cover([[-12.0, -6.0], [5.0, -6.0], [-3.0, 4.0]]));
    assert!(area.could_cover([[0.0, -5.0], [2.0, -3.0], [3.0, -9.0]]));
    assert!(!area.could_cover([[-7.0, -3.0], [-7.1, -2.0], [-8.0, -2.2]]));
    assert!(!area.could_cover([[0.5, -5.0], [2.0, -3.0], [3.0, -9.0]]));
    assert!(!area.could_cover([[-7.0, -6.0], [1.0, -7.0], [-4.0, -5.1]]));
    assert!(!area.could_cover([[-6.0, -0.9], [2.0, 1.0], [-2.0, 0.0]]));
}

/// The shapes of a made-up world, by the number of their model.
struct Made(Vec<Arc<Solid>>);

/// The same, which notes how small the things are that are asked for.
struct Asked(Made, std::cell::RefCell<Vec<f32>>);

impl Solids for Asked
{
    fn solids(&self, models: &[u32], least: f32) -> Vec<Option<Arc<Solid>>>
    {
        self.1.borrow_mut().push(least);
        return self.0.solids(models, least);
    }
}

impl Solids for Made
{
    fn solids(&self, models: &[u32], _: f32) -> Vec<Option<Arc<Solid>>>
    {
        return models.iter().map(|model| return self.0.get(usize::try_from(*model).ok()?).cloned()).collect();
    }
}

/// A flat square around the origin, `half` to each side, with a texture that is once on it.
fn plate(half: f32, color: [u8; 4], skin: Option<Arc<Skin>>) -> Arc<Solid>
{
    let shape = Shape {
        places: vec![[-half, -half, 0.0], [half, -half, 0.0], [half, half, 0.0], [-half, half, 0.0]],
        on_texture: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        light: vec![[255; 4]; 4],
        surfaces: vec![Surface { color, ..Surface::default() }],
        faces: vec![Face { corners: [0, 1, 2], surface: 0 }, Face { corners: [0, 2, 3], surface: 0 }],
        textures: Vec::new(),
    };
    return Arc::new(Solid::new(&shape, vec![Look { skin, color }]));
}

fn world(places: &[(u32, [f32; 3])], reach: f32) -> World
{
    let models = places.iter().map(|(model, _)| return *model).max().map_or(0, |most| return most.saturating_add(1));
    let model = Model { reach, ..Model::default() };
    return World {
        models: (0..models).map(|_| return model.clone()).collect(),
        placed: places.iter().map(|(model, place)| return Placed { model: *model, place: *place, turn: UPRIGHT, ..Placed::default() }).collect(),
        ..World::default()
    };
}

/// A square of 40 by 40 metres in 40 by 40 points, from (-20, 20) at its upper left.
const AREA: Area = Area { left: -20.0, far: 20.0, step: [1.0; 2], width: 40, height: 40 };

/// The colour at a place of the world.
fn at(points: &[[u8; 3]], x: f32, y: f32) -> [u8; 3]
{
    // cast: allow the places in here lie in the square
    let (column, row) = ((x - AREA.left) as usize, (AREA.far - y) as usize);
    return points.chunks(AREA.width).nth(row).and_then(|row| return row.get(column).copied()).expect("it is in the picture");
}

fn is_red([red, green, _]: [u8; 3]) -> bool
{
    return red > green.saturating_mul(2);
}

fn is_green([red, green, _]: [u8; 3]) -> bool
{
    return green > red.saturating_mul(2);
}

fn brightness([red, green, blue]: [u8; 3]) -> u16
{
    return [red, green, blue].into_iter().map(u16::from).sum();
}

#[test]
fn what_is_higher_hides_what_is_under_it_whatever_comes_first()
{
    let solids = Made(vec![plate(18.0, GREEN, None), plate(5.0, RED, None)]);
    for places in [[(0, [0.0, 0.0, 0.0]), (1, [0.0, 0.0, 3.0])], [(1, [0.0, 0.0, 3.0]), (0, [0.0, 0.0, 0.0])]]
    {
        let points = paint(&world(&places, 30.0), &solids, AREA, 2);
        assert_eq!(points.len(), 1600);
        assert!(is_red(at(&points, 0.0, 0.0)), "{:?}", at(&points, 0.0, 0.0));
        assert!(is_green(at(&points, -12.0, 12.0)));
    }
}

#[test]
fn a_roof_throws_its_shadow_away_from_the_sun()
{
    let solids = Made(vec![plate(19.0, GREEN, None), plate(3.0, RED, None)]);
    let points = paint(&world(&[(0, [0.0; 3]), (1, [0.0, 0.0, 20.0])], 30.0), &solids, AREA, 1);
    // The sun stands to the upper left, so the shadow falls to the lower right.
    let (shaded, lit) = (at(&points, 7.5, -7.5), at(&points, -7.5, 7.5));
    assert!(is_green(shaded) && is_green(lit));
    assert!(f32::from(brightness(shaded)) < f32::from(brightness(lit)) * 0.75, "{shaded:?} beside {lit:?}");
}

#[test]
fn a_roof_outside_the_tile_can_still_shade_it()
{
    let solids = Made(vec![plate(19.0, GREEN, None), plate(3.0, RED, None)]);
    let mut world = world(&[(0, [0.0; 3]), (1, [-26.0, 26.0, 40.0])], 30.0);
    world.models.last_mut().expect("roof").reach = 4.3;
    let mut sky = sa_mod_manager_world_scene::Sky::day();
    let unit = 1.0 / 6.0_f32.sqrt();
    sky.toward_sun = [-unit, unit, 2.0 * unit];
    let points = paint_in(&world, &solids, AREA, 2, &sky);
    let shadow = at(&points, -6.5, 6.5);
    let sun = at(&points, 6.5, -6.5);
    assert!(is_green(shadow) && is_green(sun));
    assert!(brightness(shadow) < brightness(sun));
}

#[test]
fn what_is_too_small_to_be_made_out_is_the_same_for_things_and_for_their_shadows()
{
    let solids = Asked(Made(vec![plate(19.0, GREEN, None), plate(3.0, RED, None)]), std::cell::RefCell::default());
    // The heights have nothing to do with it, and the small one is not made out from here.
    let mut world = world(&[(0, [0.0, 0.0, 25.0]), (1, [0.0, 0.0, 45.0])], 30.0);
    world.models.last_mut().expect("two").reach = 0.4;
    let points = paint(&world, &solids, AREA, 1);
    assert!(is_green(at(&points, 0.0, 0.0)) && is_green(at(&points, 7.5, -7.5)));
    let asked = solids.1.into_inner();
    assert!(asked.len() >= 2 && asked.iter().all(|least| return (least - 0.5).abs() < 0.001), "{asked:?}");
}

#[test]
fn a_texture_lies_on_the_ground_the_right_way_round()
{
    // Two by two pixels, blue first: red and green above, green and red below.
    let [red, green] = [[30, 30, 200, 255], [30, 200, 30, 255]];
    let packed = PackedTexture { name: "field".to_string(), width: 2, height: 2, form: PixelForm::Bgra, is_open: false, sizes: vec![[red, green, green, red].concat()] };
    let solids = Made(vec![plate(20.0, [255; 4], Some(Arc::new(Skin::new(packed))))]);
    let points = paint(&world(&[(0, [0.0; 3])], 30.0), &solids, AREA, 1);
    assert!(is_red(at(&points, -10.0, 10.0)) && is_red(at(&points, 10.0, -10.0)));
    assert!(is_green(at(&points, 10.0, 10.0)) && is_green(at(&points, -10.0, -10.0)));
}

#[test]
fn what_is_half_open_lets_the_ground_through()
{
    let solids = Made(vec![plate(19.0, GREEN, None), plate(6.0, [200, 30, 30, 90], None)]);
    let points = paint(&world(&[(1, [0.0, 0.0, 0.05]), (0, [0.0; 3])], 30.0), &solids, AREA, 1);
    let ([red, green, _], [bare_red, bare_green, _]) = (at(&points, 0.0, 0.0), at(&points, -12.0, 12.0));
    assert!(red > bare_red.saturating_add(40) && green < bare_green && green > 60, "{red}, {green} over {bare_red}, {bare_green}");
}

#[test]
fn shallow_water_shows_its_ground_and_deep_water_does_not()
{
    let solids = Made(vec![plate(20.0, RED, None)]);
    let water = |depth: f32| {
        let corners = [[-90.0, -90.0, depth], [90.0, -90.0, depth], [0.0, 160.0, depth]];
        let world = World { water: vec![WaterFace { corners }], ..world(&[(0, [0.0; 3])], 30.0) };
        return at(&paint(&world, &solids, AREA, 1), 0.0, 0.0);
    };
    assert!(is_red(water(-1.0)), "it lies under the ground");
    let ([shallow, ..], [deep, _, blue]) = (water(0.6), water(40.0));
    assert!(shallow > 100 && deep < 40 && blue > deep, "{shallow} and {deep}");
}

#[test]
fn a_stretched_picture_has_everything_in_its_place()
{
    let solids = Made(vec![plate(18.0, GREEN, None), plate(5.0, RED, None)]);
    let stretched = Area { step: [1.0, 0.5], height: 80, ..AREA };
    let points = paint(&world(&[(0, [0.0; 3]), (1, [10.0, 10.0, 1.0])], 30.0), &solids, stretched, 1);
    let at = |column: usize, row: usize| return points.chunks(40).nth(row).and_then(|row| return row.get(column).copied()).expect("it is in the picture");
    // Ten metres to the right and up are ten columns and twenty rows from the middle.
    assert!(is_red(at(30, 20)) && is_red(at(26, 28)));
    assert!(is_green(at(30, 32)) && is_green(at(10, 60)));
}

#[test]
fn a_simple_version_only_fills_what_is_empty()
{
    let solids = Made(vec![plate(5.0, GREEN, None), plate(15.0, RED, None)]);
    let mut world = world(&[(0, [0.0; 3]), (1, [0.0, 0.0, 9.0])], 30.0);
    world.far = world.placed.pop().into_iter().collect();
    let points = paint(&world, &solids, AREA, 1);
    assert!(is_green(at(&points, 0.0, 0.0)), "the thing itself is there");
    assert!(is_red(at(&points, 10.0, 10.0)));
}

#[test]
fn pieces_beside_each_other_make_the_same_picture_as_the_whole()
{
    let solids = Made(vec![plate(19.0, GREEN, None), plate(3.0, RED, None)]);
    let world = world(&[(0, [0.0; 3]), (1, [-2.0, 1.0, 12.0])], 30.0);
    let whole = paint(&world, &solids, AREA, 2);
    let half = Area { width: 20, ..AREA };
    let (left, right) = (paint(&world, &solids, half, 2), paint(&world, &solids, Area { left: 0.0, ..half }, 2));
    let rows = left.chunks(20).zip(right.chunks(20)).flat_map(|(left, right)| return [left, right].concat());
    let different = rows.zip(&whole).filter(|(one, other)| return one.iter().zip(other.iter()).any(|(one, other)| return one.abs_diff(*other) > 40)).count();
    // Only the soft rim of the shadow may differ by the grid of the sun's own picture.
    assert!(different <= 8, "{different} points differ");
}

#[test]
fn the_same_world_is_darker_at_night_than_by_day()
{
    let solids = Made(vec![plate(30.0, GREEN, None)]);
    let world = world(&[(0, [0.0; 3])], 40.0);
    let day = paint(&world, &solids, AREA, 1);
    let night = crate::paint_in(&world, &solids, AREA, 1, &sa_mod_manager_world_scene::Sky::at_hour(1.0));
    let sum = |points: &[[u8; 3]]| return points.iter().map(|point| return u32::from(brightness(*point))).sum::<u32>();
    assert!(sum(&night) * 2 < sum(&day), "{} and {}", sum(&night), sum(&day));
}
