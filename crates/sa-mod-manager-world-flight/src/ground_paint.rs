//! Colours on the ground of the world, as who holds which part of a city: a picture of the
//! whole world from above, which is laid over streets and roofs alike.

/// The picture has so many points a side.
const POINTS: u16 = 2048;
/// Red, green, blue and how much of the ground they cover, the colours dimmed by that.
type Point = [u8; 4];

#[derive(Clone, Debug)]
pub struct GroundPaint
{
    pub(crate) points: Vec<Point>,
    /// Where its upper left corner lies in the world, and how far it reaches to the right and
    /// down.
    pub(crate) corner: [f32; 2],
    pub(crate) sides: [f32; 2],
}

impl GroundPaint
{
    /// Nothing is painted yet. `corner` is the upper left one, and `sides` say how far it
    /// reaches from there to the right and down.
    #[must_use]
    pub fn over(corner: [f32; 2], sides: [f32; 2]) -> Self
    {
        let side = usize::from(POINTS);
        return Self { points: vec![[0; 4]; side.saturating_mul(side)], corner, sides };
    }

    pub(crate) fn side() -> u32
    {
        return u32::from(POINTS);
    }

    /// Paint a triangle whose corners are told by their share of both sides. `cover` says how
    /// much of the ground the colour takes, 0 to 1.
    pub fn fill(&mut self, corners: [[f32; 2]; 3], color: [u8; 3], cover: f32)
    {
        let side = f32::from(POINTS);
        let [one, two, three] = corners.map(|corner| return corner.map(|share| return share * side));
        let turn = |[a, b]: [f32; 2], [p, q]: [f32; 2], [x, y]: [f32; 2]| return (p - a) * (y - b) - (q - b) * (x - a);
        let whole = turn(one, two, three);
        if whole.abs() < 1e-6
        {
            return;
        }
        let span = |numbers: [f32; 3]| {
            let least = numbers.iter().copied().fold(f32::MAX, f32::min).clamp(0.0, side);
            let most = numbers.iter().copied().fold(f32::MIN, f32::max).clamp(0.0, side);
            // cast: allow both lie within the picture
            return (least.floor() as usize, most.ceil() as usize);
        };
        let ((left, right), (top, bottom)) = (span([one[0], two[0], three[0]]), span([one[1], two[1], three[1]]));
        for row in top..bottom
        {
            for column in left..right
            {
                // cast: allow the picture has some thousand points a side
                let middle = [column as f32 + 0.5, row as f32 + 0.5];
                // A point on the side between two triangles belongs to both, and would be
                // painted twice: each side counts only from one end to the other.
                let is_in = [(two, three), (three, one), (one, two)].iter().all(|(from, to)| {
                    let share = turn(*from, *to, middle) / whole;
                    return share > 0.0 || (share >= 0.0 && (from[1] < to[1] || (from[1] <= to[1] && from[0] < to[0])));
                });
                if is_in
                {
                    self.cover_point(column, row, color, cover);
                }
            }
        }
    }

    /// Paint a line that is so many metres wide.
    pub fn line(&mut self, [from, to]: [[f32; 2]; 2], metres: f32, color: [u8; 3], cover: f32)
    {
        let way = [(to[0] - from[0]) * self.sides[0], (to[1] - from[1]) * self.sides[1]];
        let long = way[0].hypot(way[1]);
        if long < 1e-3
        {
            return;
        }
        let aside = [-way[1] / long * metres / 2.0 / self.sides[0], way[0] / long * metres / 2.0 / self.sides[1]];
        let moved = |at: [f32; 2], times: f32| return [at[0] + aside[0] * times, at[1] + aside[1] * times];
        let [one, two, three, four] = [moved(from, 1.0), moved(to, 1.0), moved(to, -1.0), moved(from, -1.0)];
        self.fill([one, two, three], color, cover);
        self.fill([one, three, four], color, cover);
    }

    fn cover_point(&mut self, column: usize, row: usize, color: [u8; 3], cover: f32)
    {
        let point = row.checked_mul(usize::from(POINTS)).and_then(|start| return start.checked_add(column)).and_then(|at| return self.points.get_mut(at));
        if let Some([red, green, blue, solid]) = point
        {
            // cast: allow the sum of two parts of a brightness is one
            let laid = |own: u8, new: f32| return (f32::from(own) * (1.0 - cover) + new * cover).round().clamp(0.0, 255.0) as u8;
            let [new_red, new_green, new_blue] = color.map(f32::from);
            (*red, *green, *blue, *solid) = (laid(*red, new_red), laid(*green, new_green), laid(*blue, new_blue), laid(*solid, 255.0));
        }
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn at(paint: &GroundPaint, [x, y]: [usize; 2]) -> Point
    {
        return paint.points[y * usize::from(POINTS) + x];
    }

    #[test]
    fn two_triangles_beside_each_other_cover_a_square_once()
    {
        let mut paint = GroundPaint::over([0.0, 1000.0], [1000.0, 1000.0]);
        let [one, two, three, four] = [[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]];
        paint.fill([one, two, three], [200, 100, 0], 0.5);
        paint.fill([one, three, four], [200, 100, 0], 0.5);
        let painted: Vec<&Point> = paint.points.iter().filter(|point| return point[3] > 0).collect();
        assert_eq!(painted.len(), 1024 * 1024);
        assert!(painted.iter().all(|point| return **point == [100, 50, 0, 128]), "no point of the slanted side is painted twice");
        assert_eq!(at(&paint, [100, 100]), [0; 4]);
    }

    #[test]
    fn a_line_is_as_wide_in_the_world_as_it_was_asked_for()
    {
        let mut paint = GroundPaint::over([0.0, 0.0], [2048.0, 4096.0]);
        paint.line([[0.1, 0.5], [0.9, 0.5]], 20.0, [255; 3], 1.0);
        let high = (0..usize::from(POINTS)).filter(|row| return at(&paint, [1000, *row])[3] > 0).count();
        assert_eq!(high, 10, "a point is two metres high there");
        let before = paint.points.clone();
        paint.line([[0.3, 0.3], [0.3, 0.3]], 20.0, [255; 3], 1.0);
        assert_eq!(paint.points, before, "a line without a length is none");
    }
}
