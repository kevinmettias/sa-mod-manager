use super::*;

/// The stamp of the files of San Andreas: version 3.6.0.3.
const STAMP: u32 = 0x1803_FFFF;

fn section(kind: u32, body: &[u8]) -> Vec<u8>
{
    let length = u32::try_from(body.len()).expect("it is small");
    return [kind.to_le_bytes().as_slice(), &length.to_le_bytes(), &STAMP.to_le_bytes(), body].concat();
}

fn numbers(numbers: &[u32]) -> Vec<u8>
{
    return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
}

fn reals(reals: &[f32]) -> Vec<u8>
{
    return reals.iter().flat_map(|real| return real.to_le_bytes()).collect();
}

fn material(color: [u8; 4], texture: &str) -> Vec<u8>
{
    let own = section(STRUCT, &[numbers(&[0]), color.to_vec(), numbers(&[0, 1]), reals(&[1.0; 3])].concat());
    let named = section(TEXTURE, &[section(STRUCT, &[0; 4]), section(STRING, format!("{texture}\0\0\0").as_bytes())].concat());
    return section(MATERIAL, &[own, named].concat());
}

/// A triangle with light and one texture, whose corners are `size` from the origin.
fn geometry(size: f32, materials: &[Vec<u8>], numbered: &[u32]) -> Vec<u8>
{
    let format = 0x0001_0000 | HAS_TEXTURE | HAS_LIGHT;
    let face: Vec<u8> = [1_u16, 0, u16::try_from(numbered.len()).expect("few").saturating_sub(1), 2].iter().flat_map(|part| return part.to_le_bytes()).collect();
    let structure = [
        numbers(&[format, 1, 3, 1]),
        [[10, 20, 30, 255], [40, 50, 60, 255], [70, 80, 90, 255]].concat(),
        reals(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0]),
        face,
        reals(&[0.5, 0.25, 0.0, size]),
        numbers(&[1, 0]),
        reals(&[0.0, 0.0, 0.0, size, 0.0, 0.0, 0.0, size, 0.0]),
    ];
    let count = u32::try_from(numbered.len()).expect("few");
    let list = [section(STRUCT, &numbers(&[&[count], numbered].concat())), materials.concat()].concat();
    return section(GEOMETRY, &[section(STRUCT, &structure.concat()), section(MATERIAL_LIST, &list)].concat());
}

/// A model with these parts, each with the geometry of the same number.
fn model(parts: &[&str], geometries: &[Vec<u8>]) -> Vec<u8>
{
    let named = parts.iter().map(|name| return section(EXTENSION, &section(PART_NAME, name.as_bytes())));
    let count = u32::try_from(parts.len()).expect("few");
    let frames = section(FRAME_LIST, &[section(STRUCT, &numbers(&[count])), named.collect::<Vec<_>>().concat()].concat());
    let list = section(GEOMETRY_LIST, &[section(STRUCT, &numbers(&[count])), geometries.concat()].concat());
    let atomics = (0..count).map(|part| return section(ATOMIC, &section(STRUCT, &numbers(&[part, part, 5, 0]))));
    return section(CLUMP, &[section(STRUCT, &numbers(&[count, 0, 0])), frames, list, atomics.collect::<Vec<_>>().concat()].concat());
}

const NEW: u32 = u32::MAX;

#[test]
fn a_shape_has_its_corners_its_light_and_what_is_on_it()
{
    let wall = [material([1, 2, 3, 4], "Brick"), material([255; 4], "Roof")];
    let shape = shape(&model(&["house"], &[geometry(2.0, &wall, &[NEW, NEW])])).expect("it is a model");
    assert_eq!(shape.places, [[0.0; 3], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]]);
    assert_eq!(shape.on_texture, [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    assert_eq!(shape.light.first(), Some(&[10, 20, 30, 255]));
    // The file has the second corner first.
    assert_eq!(shape.faces, [Face { corners: [0, 1, 2], surface: 1 }]);
    let textures: Vec<&str> = shape.surfaces.iter().map(|surface| return surface.texture.as_str()).collect();
    assert_eq!(textures, ["brick", "roof"]);
    assert_eq!(shape.surfaces.first().map(|surface| return surface.color), Some([1, 2, 3, 4]));
}

#[test]
fn a_material_that_was_there_before_is_named_by_its_number()
{
    let shape = shape(&model(&["house"], &[geometry(2.0, &[material([9; 4], "brick")], &[NEW, 0])])).expect("it is a model");
    let textures: Vec<&str> = shape.surfaces.iter().map(|surface| return surface.texture.as_str()).collect();
    assert_eq!(textures, ["brick", "brick"]);
}

#[test]
fn what_only_shows_once_a_thing_is_broken_is_left_out()
{
    let whole = geometry(2.0, &[material([9; 4], "glass")], &[NEW]);
    let broken = geometry(7.0, &[material([9; 4], "shards")], &[NEW]);
    let shape = shape(&model(&["pane", "pane_dam"], &[whole, broken])).expect("it is a model");
    assert_eq!(shape.places.len(), 3);
    assert!(shape.surfaces.iter().all(|surface| return surface.texture == "glass"));
}

#[test]
fn the_ball_around_a_model_is_read_from_its_front()
{
    let bytes = model(&["house"], &[geometry(2.0, &[material([9; 4], "brick")], &[NEW])]);
    let read = |start: usize, length: usize| return bytes.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
    assert_eq!(ball(bytes.len(), read), Some(([0.5, 0.25, 0.0], 2.0)));
}

#[test]
fn what_moves_the_textures_can_stand_before_the_model()
{
    let house = model(&["house"], &[geometry(2.0, &[material([9; 4], "brick")], &[NEW])]);
    let bytes = [section(0x2B, &section(STRUCT, &[0; 4])), house].concat();
    let read = |start: usize, length: usize| return bytes.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
    assert_eq!(ball(bytes.len(), read).map(|(_, reach)| return reach), Some(2.0));
    assert_eq!(shape(&bytes).map(|shape| return shape.places.len()), Some(3));
}

#[test]
fn a_file_that_is_cut_short_or_no_model_is_refused_without_a_crash()
{
    let bytes = model(&["house"], &[geometry(2.0, &[material([9; 4], "brick")], &[NEW])]);
    for length in 0..bytes.len()
    {
        let cut = bytes.get(..length).expect("it is shorter");
        assert_eq!(shape(cut), None, "{length}");
        let read = |start: usize, length: usize| return cut.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
        // The ball lies in the front, so it can be there already.
        assert!(ball(cut.len(), read).is_none_or(|(_, reach)| return reach > 1.9), "{length}");
    }
    assert_eq!(shape(b"no model at all, but long enough for a header"), None);
}
