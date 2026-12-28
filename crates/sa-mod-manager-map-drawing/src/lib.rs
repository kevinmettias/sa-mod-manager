//! A map as coloured triangles. Some games draw their map from shapes and not
//! from a picture; such a map has no pixels of its own, so it is as sharp from
//! close by as it is from afar. A package's module reads the triangles out of the
//! game's files and hands them over as bytes, and the program paints the part of
//! the map that is looked at, in the size it is looked at.

mod painter;
#[cfg(test)]
mod tests;

pub use self::painter::{Painting, PictureArea};

/// The numbers of the byte form take four bytes each.
const NUMBER_BYTES: usize = 4;
/// Two numbers for the place, and the colour with one byte to fill up.
const CORNER_BYTES: usize = 3 * NUMBER_BYTES;
const TRIANGLE_BYTES: usize = 3 * NUMBER_BYTES;

/// One corner of a triangle. Where the corners of one differ in colour, it goes
/// over from the one to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner
{
    pub place: [f32; 2],
    pub color: [u8; 3],
}

/// The triangles of a map, by the numbers of their corners. A later triangle lies
/// over an earlier one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapDrawing
{
    pub corners: Vec<Corner>,
    pub triangles: Vec<[u32; 3]>,
}

impl MapDrawing
{
    /// The drawing as a module hands it over: how many corners there are, the
    /// corners, and the triangles up to the end.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8>
    {
        let corners = self.corners.len().saturating_mul(CORNER_BYTES);
        let triangles = self.triangles.len().saturating_mul(TRIANGLE_BYTES);
        let mut bytes = Vec::with_capacity(corners.saturating_add(triangles).saturating_add(NUMBER_BYTES));
        bytes.extend(u32::try_from(self.corners.len()).unwrap_or(u32::MAX).to_le_bytes());
        for corner in &self.corners
        {
            let ([x, y], [red, green, blue]) = (corner.place, corner.color);
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.extend([red, green, blue, u8::MAX]);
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
        let count = u32::from_le_bytes(*count);
        let corner_bytes = usize::try_from(count).ok().and_then(|count| return count.checked_mul(CORNER_BYTES));
        let (corners, triangles) = corner_bytes.and_then(|length| return rest.split_at_checked(length)).ok_or_else(cut_short)?;
        if triangles.is_empty()
        {
            return Err("the drawing has no triangles".to_string());
        }
        if !triangles.len().is_multiple_of(TRIANGLE_BYTES)
        {
            return Err(cut_short());
        }
        let corners: Vec<Corner> = corners.chunks_exact(CORNER_BYTES).filter_map(corner_of).collect();
        if corners.iter().flat_map(|corner| return corner.place).any(|at| return !at.is_finite())
        {
            return Err("a corner of the drawing lies nowhere".to_string());
        }
        let triangles: Vec<[u32; 3]> = triangles.chunks_exact(TRIANGLE_BYTES).filter_map(triangle_of).collect();
        if triangles.iter().flatten().any(|corner| return *corner >= count)
        {
            return Err("a triangle of the drawing names a corner that is not there".to_string());
        }
        return Ok(Self { corners, triangles });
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
