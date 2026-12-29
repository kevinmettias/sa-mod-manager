//! The shape of a model, out of a file of its own (`.wdr`) or one with several (`.wdd`).
//!
//! A model has a list of surfaces, each with the program that draws it and its textures, and
//! up to four versions for different distances, of which the first is the best. A version is
//! made of pieces, and each piece has corners, triangles and one of the surfaces.

use sa_mod_manager_world_scene::{Face, Shape, Surface};

use super::resource_data::ResourceData;
use super::textures;
use crate::texture_dictionary::plain_name;

/// The hashes of the names that the programs have for the picture of a surface:
/// `TextureSampler`, and `TextureSampler_layer0` for ground that mixes several.
const PICTURES: [u32; 2] = [0x2b51_70fd, 0xd52b_11df];

/// In which round a surface is drawn: the solid ones first, and lit ones without holes.
const SOLID: u8 = 0;
const LIT: u8 = 4;
/// Light that is laid over what is lit. At night it is a window, by day nothing.
const GLOW: u8 = 5;
const NIGHT: &str = "night";

/// The pixels of the game are brighter than what it shows, which it darkens by its own light:
/// this much of them is left, of 255.
const DAYLIGHT: u8 = 222;

/// What a corner has, one bit each: a place, two sets of four small numbers for what bends,
/// the way it looks, a colour, a second one, then places on up to eight textures.
const HAS_PLACE: u32 = 1;
const HAS_TEXTURE: u32 = 1 << 6;
const HAS_COLOR: u32 = 1 << 4;
const BEFORE_COLOR: [(u32, usize); 4] = [(1, 12), (1 << 1, 4), (1 << 2, 4), (1 << 3, 12)];
const COLORS: [(u32, usize); 2] = [(HAS_COLOR, 4), (1 << 5, 4)];
/// The form of each of these, four bits each. All models of the game have this one.
const FORMS: [u32; 2] = [0x5599_6996, 0x6755_5555];

/// The shape of the only model of a file, or of the one whose name has the hash `model`.
pub(super) fn shape(data: &ResourceData, model: Option<u32>, least: f32) -> Option<Shape>
{
    let start = match model
    {
        None => 0,
        Some(model) =>
        {
            let hashes = data.follow(0x10)?;
            let place = (0..data.count(0x14)?).find(|place| return hash_at(data, hashes, *place) == Some(model))?;
            data.list(0x18).get(place).copied().flatten()?
        }
    };
    return drawable(data, start, least);
}

fn hash_at(data: &ResourceData, hashes: usize, place: usize) -> Option<u32>
{
    return data.number(hashes.checked_add(place.checked_mul(4)?)?);
}

fn drawable(data: &ResourceData, start: usize, least: f32) -> Option<Shape>
{
    let after = |more: usize| return start.checked_add(more);
    let group = data.follow(after(8)?)?;
    let surfaces: Vec<Option<Surface>> = data.list(group.checked_add(8)?).into_iter().map(|at| return surface(data, at?)).collect();
    let mut whole = Shape { textures: data.follow(group.checked_add(4)?).map_or_else(Vec::new, |list| return textures::of_list(data, list)), ..Shape::default() };
    for model in data.list(data.follow(after(0x40)?)?).into_iter().flatten()
    {
        let of_pieces = data.follow(model.checked_add(0x10)?)?;
        for (number, piece) in data.list(model.checked_add(4)?).into_iter().enumerate()
        {
            let surface = data.count(of_pieces.checked_add(number.checked_mul(2)?)?).and_then(|surface| return surfaces.get(surface)?.as_ref());
            if let (Some(piece), Some(surface)) = (piece, surface)
            {
                add_piece(&mut whole, data, (piece, surface), least);
            }
        }
    }
    return Some(whole);
}

/// What a surface looks like; `None` for one that is not seen by day.
fn surface(data: &ResourceData, at: usize) -> Option<Surface>
{
    let after = |more: usize| return at.checked_add(more);
    let round = *data.bytes.get(after(9)?)?;
    let program = after(0x48).and_then(|at| return data.text(at)).unwrap_or_default();
    if round == GLOW && program.contains(NIGHT)
    {
        return None;
    }
    return Some(Surface { texture: picture(data, at).unwrap_or_default(), color: [DAYLIGHT, DAYLIGHT, DAYLIGHT, u8::MAX], is_solid: round == SOLID || round == LIT });
}

/// The name of the picture among what the program is given.
fn picture(data: &ResourceData, at: usize) -> Option<String>
{
    let list = |more: usize| return data.follow(at.checked_add(more)?);
    let (given, kinds, names) = (list(0x14)?, list(0x24)?, list(0x34)?);
    let count = usize::try_from(data.number(at.checked_add(0x1C)?)?).ok()?;
    let is_picture = |place: &usize| {
        let is_texture = kinds.checked_add(*place).and_then(|at| return data.bytes.get(at)) == Some(&0);
        return is_texture && hash_at(data, names, *place).is_some_and(|name| return PICTURES.contains(&name));
    };
    let place = (0..count.min(usize::from(u8::MAX))).find(is_picture)?;
    let texture = data.follow(given.checked_add(place.checked_mul(4)?)?)?;
    return Some(plain_name(&data.text(texture.checked_add(0x14)?)?));
}

/// Where in a corner its colour and its place on the texture lie.
struct Corner
{
    bytes: usize,
    color: Option<usize>,
    on_texture: Option<usize>,
}

impl Corner
{
    fn of(data: &ResourceData, declared: usize) -> Option<Self>
    {
        let has = data.number(declared)?;
        let forms = [data.number(declared.checked_add(8)?)?, data.number(declared.checked_add(12)?)?];
        if forms != FORMS || has & HAS_PLACE == 0
        {
            return None;
        }
        let length = |parts: &[(u32, usize)]| return parts.iter().filter(|(bit, _)| return has & bit != 0).fold(0_usize, |sum, (_, bytes)| return sum.saturating_add(*bytes));
        let color = length(&BEFORE_COLOR);
        return Some(Self {
            bytes: data.count(declared.checked_add(4)?)?,
            color: (has & HAS_COLOR != 0).then_some(color),
            on_texture: (has & HAS_TEXTURE != 0).then_some(color.saturating_add(length(&COLORS))),
        });
    }
}

/// So many numbers with a point; `None` as well when one of them is no number.
fn floats<const N: usize>(bytes: &[u8], at: usize) -> Option<[f32; N]>
{
    let bytes = bytes.get(at..)?.as_chunks::<4>().0.first_chunk::<N>()?;
    return Some(bytes.map(f32::from_le_bytes)).filter(|floats| return floats.iter().all(|float| return float.is_finite()));
}

/// Add the triangles of a piece that are not smaller than `least`. A piece whose corners or
/// triangles are not there is left out.
fn add_piece(whole: &mut Shape, data: &ResourceData, (piece, surface): (usize, &Surface), least: f32) -> Option<()>
{
    let after = |more: usize| return piece.checked_add(more);
    let (corners, triangles) = (data.follow(after(0x0C)?)?, data.follow(after(0x1C)?)?);
    let form = Corner::of(data, data.follow(corners.checked_add(0x10)?)?)?;
    let first = data.follow(corners.checked_add(8)?)?;
    let count = data.count(corners.checked_add(4)?)?;
    let corners = data.bytes.get(first..first.checked_add(count.checked_mul(form.bytes)?)?)?;
    let first = data.follow(triangles.checked_add(8)?)?;
    let count = usize::try_from(data.number(after(0x2C)?)?).ok()?;
    let triangles = data.bytes.get(first..first.checked_add(count.checked_mul(2)?)?)?;

    let places: Vec<Option<[f32; 3]>> = corners.chunks_exact(form.bytes.max(1)).map(|corner| return floats(corner, 0)).collect();
    let mut numbers: Vec<Option<u32>> = vec![None; places.len()];
    let of_surface = u32::try_from(whole.surfaces.len()).ok()?;
    let before = whole.faces.len();
    for triangle in triangles.as_chunks::<2>().0.as_chunks::<3>().0
    {
        let own = triangle.map(|corner| return usize::from(u16::from_le_bytes(corner)));
        let [Some(one), Some(two), Some(three)] = own.map(|corner| return places.get(corner).copied().flatten()) else
        {
            continue;
        };
        if is_smaller([one, two, three], least)
        {
            continue;
        }
        let mut number = |corner: usize| {
            let slot = numbers.get_mut(corner)?;
            if slot.is_none()
            {
                *slot = Some(add_corner(whole, corners.get(corner.checked_mul(form.bytes)?..)?, &form, surface)?);
            }
            return *slot;
        };
        let [one, two, three] = own;
        if let (Some(one), Some(two), Some(three)) = (number(one), number(two), number(three))
        {
            whole.faces.push(Face { corners: [one, two, three], surface: of_surface });
        }
    }
    if whole.faces.len() > before
    {
        whole.surfaces.push(surface.clone());
    }
    return Some(());
}

/// Add one corner; gives its number in the shape.
fn add_corner(whole: &mut Shape, corner: &[u8], form: &Corner, surface: &Surface) -> Option<u32>
{
    let number = u32::try_from(whole.places.len()).ok()?;
    let color = form.color.and_then(|at| return corner.get(at..)?.first_chunk::<4>()).unwrap_or(&[u8::MAX; 4]);
    // How much of the sky a corner sees, in place of its red. The others are for the night.
    let [_, _, sky, open] = *color;
    whole.places.push(floats(corner, 0)?);
    whole.on_texture.push(form.on_texture.and_then(|at| return floats(corner, at)).unwrap_or_default());
    whole.light.push([sky, sky, sky, if surface.is_solid { u8::MAX } else { open }]);
    return Some(number);
}

/// Whether a triangle reaches less far than `least` from one corner of the box around it to
/// the other.
fn is_smaller([one, two, three]: [[f32; 3]; 3], least: f32) -> bool
{
    let mut sum = 0.0;
    for ((a, b), c) in one.into_iter().zip(two).zip(three)
    {
        let long = a.max(b).max(c) - a.min(b).min(c);
        sum += long * long;
    }
    return sum < least * least;
}
