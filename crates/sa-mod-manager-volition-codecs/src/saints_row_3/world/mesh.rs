//! A part of a model: corners of some kinds, and pieces of triangles between them.

use sa_mod_manager_world_scene::{Face, Shape, Surface};

use super::as_seen;
use super::frame::{Material, Numbers};
use crate::prelude::*;

const HEAD: u32 = 9;
/// Where the kinds of corners are, in every head.
const KINDS: usize = 0x90;
const KIND_BYTES: usize = 24;
const GROUP_BYTES: usize = 0x30;
const PIECE_BYTES: usize = 20;

/// The forms of a corner that have the way it looks and a second direction before their places
/// on textures, only the first, or neither.
const WITH_TWO_DIRECTIONS: u8 = 2;
const WITH_ONE: u8 = 0;
const WITH_NONE: u8 = 4;
/// The form that has a colour in place of a texture.
const COLORED: u8 = 0x19;
const COLOR_AT: usize = 16;
/// How many bytes the number of a corner has in a part with very many of them.
const LONG_NUMBER: u16 = 4;
/// A place on a texture counts so many for once across.
const ACROSS: f32 = 1024.0;

/// The pixels of the game are brighter than what it shows: this much of them is left, of 255.
const DAYLIGHT: f32 = 174.0;
/// Words in the names of pictures that one can see through somewhere.
const OPEN: &[&str] = &["fence", "chain", "rail", "grate", "wire", "glass", "fol_", "tree", "leaf", "leaves", "bush", "ivy", "hedge", "plant", "decal", "cable", "lattice", "barbed", "net_"];

/// The head of a part, in a file whose bytes of corners and triangles are in another one.
#[derive(Clone, Copy)]
pub(super) struct Part<'a>
{
    file: &'a [u8],
    pub(super) at: usize,
    /// Where its bytes begin in the other file.
    start: usize,
}

struct Piece
{
    material: u16,
    kind: usize,
    first: usize,
    count: usize,
}

struct Kind
{
    count: usize,
    bytes: usize,
    form: u8,
    start: usize,
}

impl<'a> Part<'a>
{
    /// The part whose head stands at `at`, if one does. Its bytes follow those of the part
    /// before it.
    pub(super) fn read(file: &'a [u8], at: usize, before: Option<&Self>) -> Option<Self>
    {
        let is = |more: usize, wanted: u32| return at.checked_add(more).and_then(|at| return read_u32(file, at)) == Some(wanted);
        if !is(0, HEAD) || !is(0x20, 1) || !(is(0x24, 1) || is(0x24, 2)) || !is(0x38, u32::try_from(KINDS).ok()?)
        {
            return None;
        }
        let start = match before
        {
            Some(before) => before.start.checked_add(before.number(0x10)?)?,
            None => 0,
        };
        return Some(Self { file, at, start });
    }

    fn number(&self, more: usize) -> Option<usize>
    {
        return Numbers(self.file).count(self.at.checked_add(more)?);
    }

    /// Where the head ends.
    pub(super) fn end(&self) -> usize
    {
        return self.at.saturating_add(self.number(8).unwrap_or(0).max(16));
    }

    /// The box around its first group of pieces. That of the second one can be endless.
    fn bounds(&self) -> Option<[f32; 6]>
    {
        return Numbers(self.file).floats(self.at.checked_add(self.number(0x28)?)?.checked_add(4)?);
    }

    /// The pieces of its first group. The second one is the same once more, for farther away.
    fn pieces(&self) -> Option<Vec<Piece>>
    {
        let groups = self.at.checked_add(self.number(0x28)?)?;
        let first = groups.checked_add(self.number(0x24)?.checked_mul(GROUP_BYTES)?)?;
        let count = Numbers(self.file).count(groups)?.min(usize::from(u16::MAX));
        let pieces = (0..count).map(|number| {
            let at = first.checked_add(number.checked_mul(PIECE_BYTES)?)?;
            let numbers = Numbers(self.file);
            return Some(Piece {
                material: read_u16(self.file, at)?,
                kind: usize::from(read_u16(self.file, at.checked_add(2)?)?),
                first: numbers.count(at.checked_add(4)?)?,
                count: numbers.count(at.checked_add(8)?)?,
            });
        });
        return pieces.collect();
    }

    fn kinds(&self) -> Option<Vec<Kind>>
    {
        let first = self.at.checked_add(KINDS)?;
        let kinds = (0..self.number(0x30)?).map(|number| {
            let at = first.checked_add(number.checked_mul(KIND_BYTES)?)?;
            let numbers = Numbers(self.file);
            return Some(Kind {
                count: numbers.count(at)?,
                bytes: usize::from(*self.file.get(at.checked_add(4)?)?),
                form: *self.file.get(at.checked_add(5)?)?,
                start: numbers.count(at.checked_add(16)?)?,
            });
        });
        return kinds.collect();
    }

    /// The materials of all its pieces; `list` has their numbers in the file.
    pub(super) fn materials(&self, list: &[u32]) -> Vec<u32>
    {
        let pieces = self.pieces().unwrap_or_default();
        return pieces.iter().filter_map(|piece| return list.get(usize::from(piece.material)).copied()).collect();
    }

    /// Add its triangles that are not smaller than `least` to a shape. `materials` has the one
    /// for each number that a piece can have. What has neither a picture nor a colour at its
    /// corners is not seen.
    pub(super) fn add_to(&self, shape: &mut Shape, raw: &[u8], materials: &[Option<&Material>], least: f32) -> Result<(), String>
    {
        let read = || {
            let raw = raw.get(self.start..self.start.checked_add(self.number(0x10)?)?)?;
            let is_its_own = read_u32(raw, 0) == read_u32(self.file, self.at.checked_add(4)?);
            return Some((is_its_own.then_some(raw)?, self.pieces()?, self.kinds()?));
        };
        let (raw, pieces, kinds) = read().ok_or_else(|| return "a part of a model has no corners".to_string())?;
        for piece in &pieces
        {
            let material = materials.get(usize::from(piece.material)).copied().flatten();
            let is_seen = |kind: &&Kind| return kind.form == COLORED || material.is_some_and(|material| return material.picture.is_some());
            let Some(kind) = kinds.get(piece.kind).filter(is_seen) else
            {
                continue;
            };
            let numbers = (self.number(0x48).unwrap_or(0), read_u16(self.file, self.at.saturating_add(0x50)) == Some(LONG_NUMBER));
            add_piece(shape, raw, numbers, (piece, kind, material), least).ok_or_else(|| return "a piece of a model has no corners".to_string())?;
        }
        return Ok(());
    }
}

/// The middle of all parts together, and how far they reach from there.
pub(super) fn ball<'a, 'b: 'a>(parts: impl Iterator<Item = &'a Part<'b>>) -> Option<([f32; 3], f32)>
{
    let boxes = parts.filter_map(Part::bounds);
    let whole = boxes.reduce(|[a, b, c, d, e, f], [p, q, r, s, t, u]| return [a.min(p), b.min(q), c.min(r), d.max(s), e.max(t), f.max(u)]);
    let [a, b, c, d, e, f] = whole?;
    let reach = ((d - a).powi(2) + (e - b).powi(2) + (f - c).powi(2)).sqrt() / 2.0;
    return reach.is_finite().then_some(([(a + d) / 2.0, (b + e) / 2.0, (c + f) / 2.0], reach));
}

/// Add a piece: a strip of corners, each of which makes a triangle with the two before it.
/// `numbers` says where the numbers of the corners begin, and whether they are long ones.
fn add_piece(shape: &mut Shape, raw: &[u8], (numbers_at, are_long): (usize, bool), (piece, kind, material): (&Piece, &Kind, Option<&Material>), least: f32) -> Option<()>
{
    let bytes = if are_long { 4 } else { 2 };
    let first = numbers_at.checked_add(piece.first.checked_mul(bytes)?)?;
    let strip = raw.get(first..first.checked_add(piece.count.checked_mul(bytes)?)?)?;
    let corners = raw.get(kind.start..kind.start.checked_add(kind.count.checked_mul(kind.bytes)?)?)?;
    let on_texture = match kind.form
    {
        WITH_TWO_DIRECTIONS => 20,
        WITH_ONE => 16,
        WITH_NONE => 12,
        _ => usize::MAX,
    };
    let of_surface = u32::try_from(shape.surfaces.len()).ok()?;
    let before = shape.faces.len();
    let mut numbers: Vec<Option<u32>> = vec![None; kind.count];
    let mut last: [Option<(usize, [f32; 3])>; 2] = [None; 2];
    for at in (0..strip.len()).step_by(bytes)
    {
        let number = if are_long { usize::try_from(read_u32(strip, at)?).ok()? } else { usize::from(read_u16(strip, at)?) };
        let bytes = corners.get(number.checked_mul(kind.bytes)?..).unwrap_or_default();
        let new = Numbers(bytes).floats(0).map(|place| return (number, as_seen(place)));
        if let ([Some(one), Some(two)], Some(three)) = (last, new)
            && one.0 != two.0 && two.0 != three.0 && one.0 != three.0
            && !is_smaller([one.1, two.1, three.1], least)
        {
            let mut add = |(number, place): (usize, [f32; 3])| {
                let slot = numbers.get_mut(number)?;
                if slot.is_none()
                {
                    let bytes = corners.get(number.checked_mul(kind.bytes)?..)?;
                    *slot = Some(u32::try_from(shape.places.len()).ok()?);
                    shape.places.push(place);
                    let across = |at: usize| return Some(f32::from(read_u16(bytes, at)?.cast_signed()) / ACROSS);
                    shape.on_texture.push([across(on_texture).unwrap_or(0.0), across(on_texture.saturating_add(2)).unwrap_or(0.0)]);
                    let color = bytes.get(COLOR_AT..).and_then(<[u8]>::first_chunk::<3>).filter(|_| return kind.form == COLORED);
                    let [red, green, blue] = *color.unwrap_or(&[u8::MAX; 3]);
                    shape.light.push([red, green, blue, u8::MAX]);
                }
                return *slot;
            };
            let corners = [add(one)?, add(two)?, add(three)?];
            shape.faces.push(Face { corners, surface: of_surface });
        }
        last = [last[1], new];
    }
    if shape.faces.len() > before
    {
        let material = material.filter(|_| return kind.form != COLORED);
        let texture = material.and_then(|material| return material.picture.clone()).unwrap_or_default();
        let is_solid = !OPEN.iter().any(|word| return texture.contains(word));
        // cast: allow the number is held between 0 and 255
        let light = |part: f32| return (part.clamp(0.0, 1.0) * DAYLIGHT) as u8;
        let [red, green, blue] = material.map_or([1.0; 3], |material| return material.color).map(light);
        shape.surfaces.push(Surface { texture, color: [red, green, blue, u8::MAX], is_solid });
    }
    return Some(());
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
