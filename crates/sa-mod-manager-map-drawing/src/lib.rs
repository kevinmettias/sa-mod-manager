//! A map as coloured triangles. Some games draw their map from shapes and not
//! from a picture; such a map has no pixels of its own, so it is as sharp from
//! close by as it is from afar. A package's module reads the triangles out of the
//! game's files and hands them over as bytes, and the program paints the part of
//! the map that is looked at, in the size it is looked at.

mod from_above;
mod painter;
mod placed;
#[cfg(test)]
mod tests;

pub use self::painter::{Painting, PictureArea};
pub use self::placed::PlacedDrawing;

/// The numbers of the byte form take four bytes each.
const NUMBER_BYTES: usize = 4;
/// Two numbers for the place, and the colour with one byte to fill up.
const CORNER_BYTES: usize = 3 * NUMBER_BYTES;
const TRIANGLE_BYTES: usize = 3 * NUMBER_BYTES;
/// Set in the number of corners when a height for each of them follows the corners.
const HAS_HEIGHTS: u32 = 1 << 31;

/// One corner of a triangle. Where the corners of one differ in colour, it goes
/// over from the one to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner
{
    pub place: [f32; 2],
    pub color: [u8; 3],
}

/// The triangles of a map, by the numbers of their corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapDrawing
{
    pub corners: Vec<Corner>,
    /// How high each corner lies, for a map made of the things in the world: the
    /// higher triangle lies over the lower one, and they may cut through each other.
    /// Without heights a later triangle lies over an earlier one.
    pub heights: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
}

impl MapDrawing
{
    /// A map whose later triangles lie over the earlier ones.
    #[must_use]
    pub fn flat(corners: Vec<Corner>, triangles: Vec<[u32; 3]>) -> Self
    {
        return Self { corners, heights: Vec::new(), triangles };
    }

    /// Several drawings as one, in their order. Those with heights and those without
    /// do not go together: the heights are left out when one of them has none.
    #[must_use]
    pub fn joined(parts: Vec<Self>) -> Self
    {
        let mut whole = Self::default();
        let count = |of: &dyn Fn(&Self) -> usize| return parts.iter().map(of).fold(0usize, usize::saturating_add);
        whole.corners.reserve_exact(count(&|part| return part.corners.len()));
        whole.triangles.reserve_exact(count(&|part| return part.triangles.len()));
        // One that has nothing in it has no heights either, and says nothing about the others.
        let has_heights = parts.iter().all(|part| return part.corners.is_empty() || part.has_heights());
        for part in parts
        {
            let first = u32::try_from(whole.corners.len()).unwrap_or(u32::MAX);
            whole.corners.extend(part.corners);
            if has_heights
            {
                whole.heights.extend(part.heights);
            }
            whole.triangles.extend(part.triangles.iter().map(|corners| return corners.map(|corner| return corner.saturating_add(first))));
        }
        return whole;
    }

    /// Whether what lies over what is said by heights.
    #[must_use]
    pub fn has_heights(&self) -> bool
    {
        return !self.heights.is_empty() && self.heights.len() == self.corners.len();
    }

    /// The drawing as a module hands it over: how many corners there are, the
    /// corners, their heights where it has some, and the triangles up to the end.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let corners = self.corners.len().saturating_mul(CORNER_BYTES);
        let triangles = self.triangles.len().saturating_mul(TRIANGLE_BYTES);
        let heights = if self.has_heights() { self.heights.as_slice() } else { &[] };
        let others = heights.len().saturating_add(1).saturating_mul(NUMBER_BYTES);
        let mut bytes = Vec::with_capacity(corners.saturating_add(triangles).saturating_add(others));
        let count = u32::try_from(self.corners.len()).unwrap_or(HAS_HEIGHTS);
        bytes.extend((if heights.is_empty() { count } else { count | HAS_HEIGHTS }).to_le_bytes());
        for corner in &self.corners
        {
            let ([x, y], [red, green, blue]) = (corner.place, corner.color);
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.extend([red, green, blue, u8::MAX]);
        }
        for height in heights
        {
            bytes.extend(height.to_le_bytes());
        }
        for corner in self.triangles.iter().flatten()
        {
            bytes.extend(corner.to_le_bytes());
        }
        return bytes;
    }

    /// Read what [`Self::to_bytes`] wrote.
    ///
    /// # Errors
    ///
    /// When the bytes are cut short, a corner lies nowhere, or a triangle names a
    /// corner that is not there. An empty drawing is refused as well.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String>
    {
        let cut_short = || return "the drawing is cut short".to_string();
        let (count, rest) = bytes.split_first_chunk::<NUMBER_BYTES>().ok_or_else(cut_short)?;
        let stated = u32::from_le_bytes(*count);
        let count = stated & !HAS_HEIGHTS;
        let heights = if count == stated { 0 } else { count };
        let split = |bytes, count: u32, each: usize| {
            let length = usize::try_from(count).ok()?.checked_mul(each)?;
            return <[u8]>::split_at_checked(bytes, length);
        };
        let (corners, rest) = split(rest, count, CORNER_BYTES).ok_or_else(cut_short)?;
        let (heights, triangles) = split(rest, heights, NUMBER_BYTES).ok_or_else(cut_short)?;
        if triangles.is_empty()
        {
            return Err("the drawing has no triangles".to_string());
        }
        if !triangles.len().is_multiple_of(TRIANGLE_BYTES)
        {
            return Err(cut_short());
        }
        let corners: Vec<Corner> = corners.chunks_exact(CORNER_BYTES).filter_map(corner_of).collect();
        let heights: Vec<f32> = heights.as_chunks::<NUMBER_BYTES>().0.iter().map(|height| return f32::from_le_bytes(*height)).collect();
        if corners.iter().flat_map(|corner| return corner.place).chain(heights.iter().copied()).any(|at| return !at.is_finite())
        {
            return Err("a corner of the drawing lies nowhere".to_string());
        }
        let triangles: Vec<[u32; 3]> = triangles.chunks_exact(TRIANGLE_BYTES).filter_map(triangle_of).collect();
        if triangles.iter().flatten().any(|corner| return *corner >= count)
        {
            return Err("a triangle of the drawing names a corner that is not there".to_string());
        }
        return Ok(Self { corners, heights, triangles });
    }

    /// The same drawing with every corner moved, as from the game's coordinates to
    /// those of a picture.
    #[must_use]
    pub fn moved(mut self, place: impl Fn([f32; 2]) -> [f32; 2]) -> Self
    {
        for corner in &mut self.corners
        {
            corner.place = place(corner.place);
        }
        return self;
    }
}

fn corner_of(bytes: &[u8]) -> Option<Corner>
{
    let [x, y, color] = numbers(bytes)?;
    let [red, green, blue, _] = color;
    return Some(Corner { place: [f32::from_le_bytes(x), f32::from_le_bytes(y)], color: [red, green, blue] });
}

fn triangle_of(bytes: &[u8]) -> Option<[u32; 3]>
{
    return Some(numbers(bytes)?.map(u32::from_le_bytes));
}

/// Three numbers of four bytes.
fn numbers(bytes: &[u8]) -> Option<[[u8; NUMBER_BYTES]; 3]>
{
    let (first, rest) = bytes.split_first_chunk::<NUMBER_BYTES>()?;
    let (second, rest) = rest.split_first_chunk::<NUMBER_BYTES>()?;
    return Some([*first, *second, *rest.first_chunk::<NUMBER_BYTES>()?]);
}
