//! Leaving out what nobody can see from above. A city has the floors below its roofs
//! and the ground below its houses, and a map that keeps them all is several times as
//! large and as slow as one that keeps what it shows.

use std::collections::HashMap;

use crate::painter::{COLUMNS, Canvas, Coloring, ROWS};
use crate::{Corner, MapDrawing, PictureArea, PlacedDrawing};

/// How many pixels a side of the part has that is looked at in one go.
const PART: usize = 256;

/// In how many places a triangle has to be seen to be kept. One that is seen in fewer
/// is a speck even from close by, and what is below it takes its place.
const LEAST_PLACES: u32 = 4;

impl MapDrawing
{
    /// The drawing without the triangles that others cover, looked at in places that
    /// are `finest` apart. A drawing without heights stays as it is.
    #[must_use]
    pub fn seen_from_above(self, finest: f32) -> Self
    {
        if !self.has_heights() || finest.is_nan() || finest <= 0.0
        {
            return self;
        }
        // cast: allow a small whole number
        let scale = 1.0 / (finest * COLUMNS as f32);
        // What is dropped as a speck has covered something, which the second look finds.
        let large = self.without_unseen(scale, LEAST_PLACES);
        return large.without_unseen(scale, 1).with_shared_corners();
    }

    fn without_unseen(self, scale: f32, least: u32) -> Self
    {
        let placed = PlacedDrawing::new(self);
        let seen = placed.places_seen(scale);
        let mut drawing = placed.into_drawing();
        let mut seen = seen.iter();
        drawing.triangles.retain(|_| return seen.next().is_some_and(|places| return *places >= least));
        return drawing;
    }

    /// Corners that are the same in everything as one, and none without a triangle.
    fn with_shared_corners(self) -> Self
    {
        let mut shared = Self::default();
        let mut known: HashMap<([u32; 3], [u8; 3]), u32> = HashMap::new();
        for corners in &self.triangles
        {
            shared.triangles.push(corners.map(|corner| {
                let corner = usize::try_from(corner).unwrap_or(usize::MAX);
                let own = self.corners.get(corner).copied().unwrap_or(Corner { place: [0.0; 2], color: [0; 3] });
                let height = self.heights.get(corner).copied().unwrap_or_default();
                let next = u32::try_from(shared.corners.len()).unwrap_or(u32::MAX);
                return *known.entry(([own.place[0], own.place[1], height].map(f32::to_bits), own.color)).or_insert_with(|| {
                    shared.corners.push(own);
                    shared.heights.push(height);
                    return next;
                });
            }));
        }
        return shared;
    }
}

impl PlacedDrawing
{
    /// In how many places each triangle is the highest, by its number.
    fn places_seen(&self, scale: f32) -> Vec<u32>
    {
        let mut seen = vec![0u32; self.drawing().triangles.len()];
        let rows = PART.saturating_mul(ROWS);
        let mut canvas = Canvas::new(PART.saturating_mul(COLUMNS), rows, true);
        for area in self.parts(scale)
        {
            let numbers = self.triangles_in(area);
            if numbers.is_empty()
            {
                continue;
            }
            canvas.clear();
            for number in numbers
            {
                let corners = usize::try_from(number).ok().and_then(|number| return self.drawing().triangles.get(number));
                // One more than its number, as a place without a triangle has zero.
                let mark = Coloring::Even(number.saturating_add(1));
                if let Some(shape) = corners.and_then(|corners| return self.drawing().shape_in(*corners, area, Some(mark)))
                {
                    shape.fill(&mut canvas, 0..rows);
                }
            }
            for mark in &canvas.samples
            {
                let number = mark.checked_sub(1).and_then(|number| return usize::try_from(number).ok());
                if let Some(count) = number.and_then(|number| return seen.get_mut(number))
                {
                    *count = count.saturating_add(1);
                }
            }
        }
        return seen;
    }

    /// The whole drawing in parts of one size.
    fn parts(&self, scale: f32) -> impl Iterator<Item = PictureArea>
    {
        let [from, to] = self.reach().map(|corner| return corner.map(|at| return at * scale));
        // cast: allow the parts of a map are few
        let count = |axis: usize| {
            let length = to.get(axis).zip(from.get(axis)).map_or(0.0, |(to, from)| return to - from);
            return (length / PART as f32).ceil().max(1.0) as usize;
        };
        let (across, down) = (count(0), count(1));
        return (0..down).flat_map(move |row| {
            return (0..across).map(move |column| {
                // cast: allow as above
                let at = |start: f32, index: usize| return start + index.saturating_mul(PART) as f32;
                return PictureArea { left: at(from[0], column), top: at(from[1], row), width: PART, height: PART, scale };
            });
        });
    }
}
