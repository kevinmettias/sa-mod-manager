//! Painting a part of a drawing. Every pixel is looked at in thirty-two places and
//! shows the average of what is there, so an edge is smooth and two triangles that
//! share one leave no seam: a place belongs to one of them, never to none or both.

use std::rc::Rc;

use crate::{MapDrawing, PlacedDrawing};

mod shape;

pub(crate) use self::shape::{Coloring, Shape};

/// How many places of a pixel are looked at from top to bottom and from left to
/// right. The rows are shifted against each other, so that an upright edge has as
/// many steps as a level one.
pub(crate) const ROWS: usize = 8;
pub(crate) const COLUMNS: usize = 4;
/// The two as powers of two, for the average.
const PLACES_SHIFT: u32 = 5;

/// How far each row is shifted, in shares of a column. Rows that follow each other
/// are far apart.
const ROW_SHIFTS: [f32; ROWS] = [0.0625, 0.5625, 0.3125, 0.8125, 0.1875, 0.6875, 0.4375, 0.9375];

/// How many rows of pixels are painted at a time, to stay within the processor's
/// own memory.
const BAND: usize = 16;

/// Every second byte of a colour, for adding up four channels as two pairs.
const PAIR: u32 = 0x00ff_00ff;

/// A part of a map in the pixels of the size it is painted in: `scale` pixels for
/// one unit of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureArea
{
    pub left: f32,
    pub top: f32,
    pub width: usize,
    pub height: usize,
    pub scale: f32,
}

/// The painted pixels, row by row: red, green, blue and how much of the pixel the
/// drawing covers, the colours already weighed by it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painting
{
    pub pixels: Vec<[u8; 4]>,
    /// Whether the drawing covers every pixel.
    pub is_full: bool,
}

/// The places of some rows of a painting: what is seen at each, and how high that
/// lies when the drawing has heights.
pub(crate) struct Canvas
{
    pub(crate) samples: Vec<u32>,
    heights: Vec<f32>,
    /// How many places a row has.
    across: usize,
}

impl Canvas
{
    pub(crate) fn new(across: usize, rows: usize, has_heights: bool) -> Self
    {
        let places = across.saturating_mul(rows);
        return Self { samples: vec![0; places], heights: vec![f32::NEG_INFINITY; if has_heights { places } else { 0 }], across };
    }

    pub(crate) fn clear(&mut self)
    {
        self.samples.fill(0);
        self.heights.fill(f32::NEG_INFINITY);
    }
}

impl PlacedDrawing
{
    /// Paint a part of the drawing.
    #[must_use]
    pub fn paint(&self, area: PictureArea) -> Painting
    {
        let found = self.triangles_in(area);
        let triangles = found.iter().filter_map(|number| return self.drawing().triangles.get(usize::try_from(*number).ok()?));
        return paint(self.drawing(), triangles, area);
    }
}

impl MapDrawing
{
    /// Paint a part of the drawing, once. For more than one part, see
    /// [`PlacedDrawing`].
    #[must_use]
    pub fn paint(&self, area: PictureArea) -> Painting
    {
        return paint(self, self.triangles.iter(), area);
    }

    /// Where the corners of a triangle are.
    pub(crate) fn places_of(&self, corners: [u32; 3]) -> Option<[[f32; 2]; 3]>
    {
        let [first, second, third] = corners.map(|corner| return usize::try_from(corner).ok().and_then(|corner| return self.corners.get(corner)));
        return Some([first?.place, second?.place, third?.place]);
    }

    /// A triangle as it lies in an area; none when it does not reach into it.
    pub(crate) fn shape_in(&self, corners: [u32; 3], area: PictureArea, coloring: Option<Coloring>) -> Option<Shape>
    {
        // cast: allow the sides of a picture are far below what an f32 holds exactly
        let (width, height) = (area.width as f32, area.height as f32);
        let places = self.places_of(corners)?.map(|[x, y]| return [x * area.scale - area.left, y * area.scale - area.top]);
        let reaches = |axis: usize, end: f32| {
            let along = places.map(|place| return place.get(axis).copied().unwrap_or_default());
            return along.iter().any(|at| return *at > 0.0) && along.iter().any(|at| return *at < end);
        };
        if !reaches(0, width) || !reaches(1, height)
        {
            return None;
        }
        let [first, second, third] = corners.map(|corner| return usize::try_from(corner).unwrap_or(usize::MAX));
        let heights = self.heights.get(first).zip(self.heights.get(second)).zip(self.heights.get(third));
        let heights = heights.map(|((first, second), third)| return [*first, *second, *third]);
        let color = |corner: usize| return self.corners.get(corner).map(|corner| return corner.color).unwrap_or_default();
        let coloring = coloring.unwrap_or_else(|| return Coloring::of(places, [color(first), color(second), color(third)]));
        return Some(Shape::of(places, heights, coloring));
    }
}

fn paint<'drawing>(drawing: &MapDrawing, triangles: impl Iterator<Item = &'drawing [u32; 3]>, area: PictureArea) -> Painting
{
    let shapes = triangles.filter_map(|corners| return drawing.shape_in(*corners, area, None)).collect();
    let bands = in_bands(shapes, area.height);
    let mut pixels = Vec::with_capacity(area.width.saturating_mul(area.height));
    let across = area.width.saturating_mul(COLUMNS);
    let mut canvas = Canvas::new(across, BAND.saturating_mul(ROWS), drawing.has_heights());
    for (top, shapes) in (0..area.height).step_by(BAND).zip(&bands)
    {
        canvas.clear();
        let rows = top.saturating_mul(ROWS)..top.saturating_add(BAND).min(area.height).saturating_mul(ROWS);
        for shape in shapes
        {
            shape.fill(&mut canvas, rows.clone());
        }
        let wanted = area.width.saturating_mul(BAND.min(area.height.saturating_sub(top)));
        let band = canvas.samples.chunks_exact(across.saturating_mul(ROWS).max(1));
        pixels.extend(band.flat_map(|row| return averaged(row, across)).take(wanted));
    }
    let is_full = pixels.iter().all(|[.., covered]| return *covered == u8::MAX);
    return Painting { pixels, is_full };
}

/// The shapes that reach into each band of a painting, in their order.
fn in_bands(shapes: Vec<Shape>, height: usize) -> Vec<Vec<Rc<Shape>>>
{
    let mut bands: Vec<Vec<Rc<Shape>>> = vec![Vec::new(); height.div_ceil(BAND)];
    for shape in shapes
    {
        let [first, last] = shape.rows().map(|row| return row.div_euclid(BAND.saturating_mul(ROWS)));
        let shape = Rc::new(shape);
        for band in bands.iter_mut().take(last.saturating_add(1)).skip(first)
        {
            band.push(Rc::clone(&shape));
        }
    }
    return bands;
}

/// One row of pixels out of the rows of places in it.
fn averaged(places: &[u32], across: usize) -> impl Iterator<Item = [u8; 4]>
{
    let mut pairs = vec![[0u32; 2]; across / COLUMNS];
    for row in places.chunks_exact(across.max(1))
    {
        for (pair, four) in pairs.iter_mut().zip(row.chunks_exact(COLUMNS))
        {
            for place in four
            {
                // Thirty-two times 255 fits the sixteen bits each channel has here.
                pair[0] = pair[0].wrapping_add(place & PAIR);
                pair[1] = pair[1].wrapping_add((place >> 8) & PAIR);
            }
        }
    }
    let half = PAIR & 0x0010_0010;
    return pairs.into_iter().map(move |[even, odd]| {
        let mean = |pair: u32| return (pair.wrapping_add(half) >> PLACES_SHIFT) & PAIR;
        return (mean(even) | (mean(odd) << 8)).to_le_bytes();
    });
}
