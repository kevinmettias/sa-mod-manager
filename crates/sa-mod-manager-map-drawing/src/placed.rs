//! A drawing with a list of what lies where. A map with a million triangles is looked
//! at in small parts, and each part should take as long as what is in it.

use crate::{MapDrawing, PictureArea};

/// How many cells the longer side of the drawing is divided into.
const CELLS: f32 = 128.0;

/// A drawing and the cells its triangles reach into.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlacedDrawing
{
    drawing: MapDrawing,
    cells: Cells,
}

/// Equal squares over the drawing.
#[derive(Clone, Debug, Default, PartialEq)]
struct Cells
{
    left_top: [f32; 2],
    side: f32,
    /// How many there are across and down.
    count: [usize; 2],
    /// Where the triangles of each cell begin in `triangles`, and the end.
    starts: Vec<usize>,
    /// The numbers of the triangles, cell by cell, in their order.
    triangles: Vec<u32>,
}

impl PlacedDrawing
{
    #[must_use]
    pub fn new(drawing: MapDrawing) -> Self
    {
        let cells = Cells::of(&drawing);
        return Self { drawing, cells };
    }

    #[must_use]
    pub fn drawing(&self) -> &MapDrawing
    {
        return &self.drawing;
    }

    pub(crate) fn into_drawing(self) -> MapDrawing
    {
        return self.drawing;
    }

    /// The upper left and the lower right end of the drawing.
    pub(crate) fn reach(&self) -> [[f32; 2]; 2]
    {
        // cast: allow there are a hundred cells on a side
        let far = |axis: usize| return self.cells.count.get(axis).copied().unwrap_or(1) as f32 * self.cells.side;
        let [left, top] = self.cells.left_top;
        return [[left, top], [left + far(0), top + far(1)]];
    }

    /// The triangles that may reach into an area, by their numbers and in their order.
    pub(crate) fn triangles_in(&self, area: PictureArea) -> Vec<u32>
    {
        // cast: allow the sides of a picture are far below what an f32 holds exactly
        let (width, height) = (area.width as f32, area.height as f32);
        let [left, top] = [area.left / area.scale, area.top / area.scale];
        let [columns, rows] = self.cells.reached([left, top], [left + width / area.scale, top + height / area.scale]);
        let mut found = Vec::new();
        for row in rows
        {
            for column in columns.clone()
            {
                found.extend_from_slice(self.cells.at(column, row));
            }
        }
        found.sort_unstable();
        found.dedup();
        return found;
    }
}

impl Cells
{
    fn of(drawing: &MapDrawing) -> Self
    {
        let places = || return drawing.corners.iter().map(|corner| return corner.place);
        let [left, top] = places().fold([f32::INFINITY; 2], |least, [x, y]| return [least[0].min(x), least[1].min(y)]);
        let [right, bottom] = places().fold([f32::NEG_INFINITY; 2], |most, [x, y]| return [most[0].max(x), most[1].max(y)]);
        let side = (right - left).max(bottom - top) / CELLS;
        if !side.is_finite() || side <= 0.0
        {
            return Self { side: 1.0, count: [1, 1], starts: vec![0, drawing.triangles.len()], triangles: all_of(drawing), ..Self::default() };
        }
        // cast: allow there are a hundred cells on a side
        let count = [right - left, bottom - top].map(|length| return (length / side).ceil().max(1.0) as usize);
        let mut cells = Self { left_top: [left, top], side, count, ..Self::default() };
        cells.fill(drawing);
        return cells;
    }

    /// Put each triangle into its cells: count them, make room, and write them down.
    fn fill(&mut self, drawing: &MapDrawing)
    {
        let [across, down] = self.count;
        let mut counts = vec![0usize; across.saturating_mul(down).saturating_add(1)];
        self.each_cell(drawing, |cell, _| {
            if let Some(count) = counts.get_mut(cell.saturating_add(1))
            {
                *count = count.saturating_add(1);
            }
        });
        let mut sum = 0usize;
        self.starts = counts.iter().map(|count| {
            sum = sum.saturating_add(*count);
            return sum;
        }).collect();
        let mut triangles = vec![0u32; sum];
        let mut next = self.starts.clone();
        self.each_cell(drawing, |cell, number| {
            let Some(at) = next.get_mut(cell) else
            {
                return;
            };
            if let Some(place) = triangles.get_mut(*at)
            {
                *place = number;
            }
            *at = at.saturating_add(1);
        });
        self.triangles = triangles;
    }

    fn each_cell(&self, drawing: &MapDrawing, mut found: impl FnMut(usize, u32))
    {
        for (number, corners) in (0u32..).zip(&drawing.triangles)
        {
            let Some(places) = drawing.places_of(*corners) else
            {
                continue;
            };
            let [columns, rows] = self.reached(edge(places, f32::min), edge(places, f32::max));
            for row in rows
            {
                for column in columns.clone()
                {
                    found(row.saturating_mul(self.count[0]).saturating_add(column), number);
                }
            }
        }
    }

    /// The columns and the rows of cells between two places. What lies outside of all
    /// cells counts to the ones at the edge.
    fn reached(&self, from: [f32; 2], to: [f32; 2]) -> [std::ops::Range<usize>; 2]
    {
        // cast: allow a place left of the first cell counts to it, and there are few cells
        let cell = |at: f32, start: f32| return ((at - start) / self.side).max(0.0) as usize;
        let range = |from: f32, to: f32, start: f32, count: usize| {
            let last = count.saturating_sub(1);
            return cell(from, start).min(last)..cell(to, start).min(last).saturating_add(1);
        };
        return [range(from[0], to[0], self.left_top[0], self.count[0]), range(from[1], to[1], self.left_top[1], self.count[1])];
    }

    fn at(&self, column: usize, row: usize) -> &[u32]
    {
        let cell = row.saturating_mul(self.count[0]).saturating_add(column);
        let range = self.starts.get(cell).zip(self.starts.get(cell.saturating_add(1)));
        return range.and_then(|(from, to)| return self.triangles.get(*from..*to)).unwrap_or_default();
    }
}

fn all_of(drawing: &MapDrawing) -> Vec<u32>
{
    return (0u32..).zip(&drawing.triangles).map(|(number, _)| return number).collect();
}

/// The least or the greatest of three places on both axes.
fn edge([first, second, third]: [[f32; 2]; 3], of: impl Fn(f32, f32) -> f32) -> [f32; 2]
{
    return [of(of(first[0], second[0]), third[0]), of(of(first[1], second[1]), third[1])];
}
