//! An icon of the game drawn as outlines, for a game whose own is so small that it
//! cannot be sharp. It is drawn on a square of 16 by 16, x to the right and y down, one
//! part over the other, and gets the black rim that such icons have.

mod coverage;
mod path;

use super::super::MapImage;
use super::super::territories::parse_color;
use coverage::{Contour, SIDE, Shape, coverage, disc, holes_filled};
use path::contours_of;
use crate::prelude::Deserialize;

/// The side of the square that the outlines are written on.
const SQUARE: f32 = 16.0;

/// How far the black rim reaches around everything that is drawn.
const RIM: f32 = 1.1;

/// An icon of the game with a side of more pixels than this was made large, as by a
/// mod, and is shown as it is.
const SMALL: u32 = 24;

/// Two lines that meet sharper than this end flat, and not in a long point.
const LONGEST_POINT: f32 = 2.0;

/// The pieces of a curve turn so little that a point between two of them is round. This
/// is the cosine of the turn.
const HARDLY_TURNED: f32 = 0.8;

/// One part as the package writes it: an outline that is filled, or a line.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PartSchema
{
    /// As in the `d` of a path in SVG, with `M`, `L`, `H`, `V`, `Q`, `C` and `Z`.
    path: String,
    color: String,
    /// How wide the line is. Without it the outline is filled.
    width: Option<f32>,
    /// The line has round ends and corners.
    #[serde(default)]
    round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pen
{
    Filled,
    Line
    {
        width: f32,
        is_round: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Part
{
    contours: Vec<Contour>,
    color: [u8; 3],
    pen: Pen,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IconDrawing
{
    parts: Vec<Part>,
}

impl IconDrawing
{
    pub(super) fn of(parts: Vec<PartSchema>) -> Result<Self, String>
    {
        let mut drawn = Vec::with_capacity(parts.len());
        for part in parts
        {
            let color = parse_color(&part.color).ok_or_else(|| return format!("the colour `{}`, which is not one as `#d02030`", part.color))?;
            if part.width.is_some_and(|width| return !(width > 0.0 && width <= SQUARE))
            {
                return Err("a line whose width is not between 0 and 16".to_string());
            }
            let pen = part.width.map_or(Pen::Filled, |width| return Pen::Line { width, is_round: part.round });
            drawn.push(Part { contours: contours_of(&part.path)?, color, pen });
        }
        return if drawn.is_empty() { Err("no parts".to_string()) } else { Ok(Self { parts: drawn }) };
    }

    /// Whether this is shown and not the picture that the game has.
    pub(super) fn stands_for(picture: &MapImage) -> bool
    {
        return picture.width.max(picture.height) <= SMALL;
    }

    /// The icon as a large picture with straight alpha.
    pub(super) fn picture(&self) -> MapImage
    {
        let shapes: Vec<(Shape, [u8; 3])> = self.parts.iter().map(|part| return (part.shape(), part.color)).collect();
        let around = self.parts.iter().flat_map(Part::rim).collect();
        let mut pixels: Vec<([f32; 3], f32)> = holes_filled(&coverage(&around)).into_iter().map(|cover| return ([0.0; 3], cover)).collect();
        for (shape, color) in &shapes
        {
            for ((under, _), cover) in pixels.iter_mut().zip(coverage(shape))
            {
                under.iter_mut().zip(color).for_each(|(under, over)| *under += (f32::from(*over) - *under) * cover);
            }
        }
        let rgba = pixels.into_iter().flat_map(|([red, green, blue], cover)| {
            // cast: allow the value is rounded and kept between 0 and 255
            return [red, green, blue, cover * 255.0].map(|part| return part.round().clamp(0.0, 255.0) as u8);
        });
        let side = u32::try_from(SIDE).unwrap_or(0);
        return MapImage { width: side, height: side, rgba: rgba.collect() };
    }
}

impl Part
{
    /// Everything that the part covers.
    fn shape(&self) -> Shape
    {
        return match self.pen
        {
            // Together, so that an outline within another one is a hole.
            Pen::Filled => vec![self.contours.clone()],
            Pen::Line { width, is_round } => self.contours.iter().flat_map(|contour| return line(contour, width / 2.0, is_round)).collect(),
        };
    }

    /// What the part and the rim around it cover.
    fn rim(&self) -> Shape
    {
        let Pen::Line { width, is_round } = self.pen else
        {
            return self.contours.iter().flat_map(|contour| return widened(contour)).collect();
        };
        let mut wide = Shape::new();
        for contour in &self.contours
        {
            wide.extend(line(contour, width / 2.0 + RIM, is_round));
            // A flat end has the rim before it too.
            if !is_round && contour.first() != contour.last()
            {
                let ends = [contour.first_chunk(), contour.last_chunk()].into_iter().flatten();
                wide.extend(ends.filter_map(|[from, to]| return stretch(*from, *to, width / 2.0)).flat_map(|end| return widened(&end)));
            }
        }
        return wide;
    }
}

/// A line of twice `reach` along a contour, as pieces that lie over each other.
fn line(contour: &[[f32; 2]], reach: f32, is_round: bool) -> Shape
{
    let mut points = contour.to_vec();
    points.dedup();
    let is_closed = points.len() > 2 && points.first() == points.last();
    let mut pieces: Vec<Contour> = points.array_windows().filter_map(|[from, to]| return stretch(*from, *to, reach)).collect();
    if is_round && !is_closed
    {
        pieces.extend(points.first().into_iter().chain(points.last()).map(|end| return disc(*end, reach)));
    }
    points.extend(is_closed.then(|| return points.get(1).copied()).flatten());
    for [from, corner, to] in points.array_windows()
    {
        let is_turned = !is_round || cosine([*from, *corner, *to]) > HARDLY_TURNED;
        pieces.extend(if is_turned { joint([*from, *corner, *to], reach) } else { Some(disc(*corner, reach)) });
    }
    return pieces.into_iter().map(|piece| return vec![piece]).collect();
}

/// The cosine of the turn at a corner: 1 for straight on.
fn cosine([from, corner, to]: [[f32; 2]; 3]) -> f32
{
    let directions = direction(from, corner).zip(direction(corner, to));
    return directions.map_or(1.0, |(before, after)| return before[0] * after[0] + before[1] * after[1]);
}

/// The direction from one point to another, one long. None when they are the same.
fn direction([left, top]: [f32; 2], [right, bottom]: [f32; 2]) -> Option<[f32; 2]>
{
    let length = (right - left).hypot(bottom - top);
    return (length > f32::EPSILON).then(|| return [(right - left) / length, (bottom - top) / length]);
}

/// One straight piece of a line.
fn stretch(from: [f32; 2], to: [f32; 2], reach: f32) -> Option<Contour>
{
    let [along, down] = direction(from, to)?;
    let aside = |[x, y]: [f32; 2], side: f32| return [x - down * side, y + along * side];
    return Some(vec![aside(from, reach), aside(to, reach), aside(to, -reach), aside(from, -reach)]);
}

/// What is missing on the outer side of a corner between two straight pieces.
fn joint([from, corner, to]: [[f32; 2]; 3], reach: f32) -> Option<Contour>
{
    let (before, after) = (direction(from, corner)?, direction(corner, to)?);
    let turn = before[0] * after[1] - before[1] * after[0];
    if turn.abs() < 1e-4
    {
        return None;
    }
    let side = -reach * turn.signum();
    let ends = [before, after].map(|[along, down]| return [corner[0] - down * side, corner[1] + along * side]);
    // The point lies as far out as the angle between both is narrow.
    let half = f32::midpoint(1.0, cosine([from, corner, to])).max(0.0).sqrt();
    let mut piece = vec![corner, ends[0]];
    if half * LONGEST_POINT > 1.0
    {
        let middle = [ends[0][0] + ends[1][0] - corner[0] * 2.0, ends[0][1] + ends[1][1] - corner[1] * 2.0];
        let length = middle[0].hypot(middle[1]).max(f32::EPSILON);
        piece.push([corner[0] + middle[0] / length * reach / half, corner[1] + middle[1] / length * reach / half]);
    }
    piece.push(ends[1]);
    return Some(piece);
}

/// What an outline encloses, wider by the rim on every side.
fn widened(contour: &Contour) -> Shape
{
    let around: Vec<[f32; 2]> = contour.iter().chain(contour.first()).copied().collect();
    let mut wide = line(&around, RIM, true);
    wide.push(vec![contour.clone()]);
    return wide;
}

#[cfg(test)]
mod tests;
