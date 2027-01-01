use super::*;

fn crate_and_two_of_it() -> World
{
    let model = Model { shape: "10:20".to_string(), textures: "30:40".to_string(), middle: [0.0, 0.0, 1.0], reach: 2.0 };
    let upright = Placed { place: [5.0, 6.0, 7.0], ..Placed::default() };
    // A quarter turn to the left about the upright axis.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let turned = Placed { model: 0, place: [100.0, 0.0, 0.0], turn: [0.0, 0.0, half, half], ..Placed::default() };
    let water = WaterFace { corners: [[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 9.0, 0.0]] };
    return World { models: vec![model], placed: vec![upright, turned], near_only: 1, far: vec![upright], water: vec![water] };
}

fn bricks() -> PackedTexture
{
    return PackedTexture { name: "brick".to_string(), width: 8, height: 4, form: PixelForm::Dxt3, is_open: true, sizes: vec![vec![1; 32], vec![2; 16]] };
}

fn square() -> Shape
{
    return Shape {
        places: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
        on_texture: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        light: vec![[200, 190, 180, 255]; 4],
        surfaces: vec![Surface { texture: "brick".to_string(), color: [255; 4], is_solid: true }],
        faces: vec![Face { corners: [0, 1, 2], surface: 0 }, Face { corners: [0, 2, 3], surface: 0 }],
        textures: vec![bricks()],
    };
}

#[test]
fn a_world_comes_back_as_it_was()
{
    let world = crate_and_two_of_it();
    let bytes = world.to_bytes();
    assert_eq!(World::from_bytes(&bytes), Ok(world.clone()));
    assert!(World::from_bytes(bytes.get(..bytes.len().saturating_sub(1)).expect("some")).is_err());
    assert!(World::from_bytes(&[bytes, vec![0]].concat()).is_err(), "something is left over");
    let mut stranger = world;
    stranger.models.clear();
    assert!(World::from_bytes(&stranger.to_bytes()).expect_err("no such model").contains("model"));
}

#[test]
fn from_afar_a_simple_version_stands_for_what_is_only_seen_from_close_by()
{
    let world = crate_and_two_of_it();
    let afar = world.from_afar().expect("one of them is only seen from close by");
    let places: Vec<[f32; 3]> = afar.placed.iter().map(|placed| return placed.place).collect();
    assert_eq!(places, [[5.0, 6.0, 7.0], [100.0, 0.0, 0.0]], "the simple one, and what has none");
    assert_eq!((afar.models, afar.water, afar.far.len()), (world.models.clone(), world.water.clone(), 0));
    assert_eq!(World { near_only: 0, ..world }.from_afar(), None);
}

/// Two houses with one simple version for both, which has a simpler one; a lamp without one.
fn linked_street() -> World
{
    let model = Model { reach: 2.0, ..Model::default() };
    let at = |x: f32, simple: Option<u32>| return Placed { place: [x, 0.0, 0.0], simple, ..Placed::default() };
    let near = vec![Placed { scale: [2.0, 0.5], ..at(0.0, Some(0)) }, at(20.0, Some(0)), at(40.0, None)];
    let far = vec![Placed { gives_way: 150.0, ..at(10.0, Some(1)) }, Placed { gives_way: 400.0, ..at(12.0, None) }];
    return World { models: vec![model], placed: near, near_only: 2, far, water: Vec::new() };
}

#[test]
fn links_and_scales_come_back_and_a_world_without_them_is_written_as_before()
{
    let world = linked_street();
    let bytes = world.to_bytes();
    assert_eq!(World::from_bytes(&bytes), Ok(world.clone()));
    assert!(world.is_linked() && !crate_and_two_of_it().is_linked());
    assert_eq!([&bytes, &crate_and_two_of_it().to_bytes()].map(|bytes| return bytes.first().copied()), [Some(3), Some(2)]);
    for wrong in [2, 1]
    {
        // One that is not there, and one that leads back to itself.
        let mut torn = world.clone();
        torn.far.last_mut().expect("two").simple = Some(wrong);
        assert!(World::from_bytes(&torn.to_bytes()).expect_err("it has no end").contains("simple version"));
    }
}

#[test]
fn from_afar_only_the_closest_simple_versions_are_seen()
{
    let world = linked_street();
    let places = |placed: &[Placed]| return placed.iter().map(|placed| return placed.place[0]).collect::<Vec<_>>();
    assert_eq!(places(&world.closest_simple()), [10.0], "the simpler one lies over it");
    let afar = world.from_afar().expect("two are seen from close by");
    assert_eq!(places(&afar.placed), [10.0, 40.0]);
    assert!(World::from_bytes(&afar.to_bytes()).is_ok(), "it names nothing that is not there");
    let mut hill = world;
    hill.placed.insert(0, Placed { place: [5.0, 0.0, 0.0], simple: Some(1), ..Placed::default() });
    hill.near_only = 3;
    assert_eq!(places(&hill.from_afar().expect("some are near").placed), [10.0, 5.0, 40.0], "only a simpler one stands for it, so it is there itself");
}

#[test]
fn a_thing_is_scaled_before_it_is_turned()
{
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let placed = Placed { place: [100.0, 0.0, 0.0], turn: [0.0, 0.0, half, half], scale: [2.0, 0.5], ..Placed::default() };
    assert_eq!(placed.in_world([1.0, 0.0, 4.0]).map(f32::round), [100.0, 2.0, 2.0]);
    assert!((placed.reaching(3.0) - 6.0).abs() < 0.001);
}

#[test]
fn a_thing_is_turned_before_it_is_put_in_its_place()
{
    let world = crate_and_two_of_it();
    let at = |thing: usize, point| {
        let [x, y, z] = world.placed.get(thing).expect("it is there").in_world(point);
        return [x, y, z].map(|number| return (number * 100.0).round() / 100.0);
    };
    assert_eq!(at(0, [1.0, 2.0, 3.0]), [6.0, 8.0, 10.0]);
    // What pointed right points ahead now, and what is up stays up.
    assert_eq!(at(1, [1.0, 0.0, 0.0]), [100.0, 1.0, 0.0]);
    assert_eq!(at(1, [0.0, 2.0, 5.0]), [98.0, 0.0, 5.0]);
}

#[test]
fn shapes_come_back_and_can_be_put_together()
{
    let shapes = vec![square(), Shape::default()];
    assert_eq!(Shape::all_from_bytes(&Shape::all_to_bytes(&shapes)), Ok(shapes));
    let mut both = square();
    both.add(square());
    assert_eq!((both.places.len(), both.surfaces.len(), both.textures.len()), (8, 2, 2));
    assert_eq!(both.faces.last(), Some(&Face { corners: [4, 6, 7], surface: 1 }));
    let mut wrong = square();
    wrong.faces.push(Face { corners: [0, 1, 4], surface: 0 });
    assert!(Shape::all_from_bytes(&Shape::all_to_bytes(&[wrong])).expect_err("no such corner").contains("corner"));
}

#[test]
fn textures_come_back_in_every_size()
{
    let texture = bricks();
    let places = vec![vec![texture.clone()], Vec::new(), vec![texture]];
    let bytes = PackedTexture::all_to_bytes(&places);
    assert_eq!(PackedTexture::all_from_bytes(&bytes), Ok(places));
    assert!(PackedTexture::all_from_bytes(bytes.get(..40).expect("some")).is_err());
}

#[test]
fn a_length_that_cannot_be_true_is_refused_at_once()
{
    // The number of the form, then four billion models.
    let bytes = [1_u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat();
    assert!(World::from_bytes(&bytes).is_err());
    assert!(Shape::all_from_bytes(&bytes).is_err());
    assert!(PackedTexture::all_from_bytes(&bytes).is_err());
}
