use super::*;

fn crate_and_two_of_it() -> World
{
    let model = Model { shape: "10:20".to_string(), textures: "30:40".to_string(), middle: [0.0, 0.0, 1.0], reach: 2.0 };
    let upright = Placed { model: 0, place: [5.0, 6.0, 7.0], turn: [0.0, 0.0, 0.0, 1.0] };
    // A quarter turn to the left about the upright axis.
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let turned = Placed { model: 0, place: [100.0, 0.0, 0.0], turn: [0.0, 0.0, half, half] };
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
