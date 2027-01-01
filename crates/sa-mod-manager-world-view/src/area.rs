//! A part of the world and how large it is painted.

/// What is painted: rows of points from the far side to the near one. The world's second
/// number grows away from the one who looks at the map, so the first row has the greatest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area
{
    /// The least of the world's first number.
    pub left: f32,
    /// The greatest of the world's second number.
    pub far: f32,
    /// How much of the world one point covers, to the right and down.
    pub step: [f32; 2],
    pub width: usize,
    pub height: usize,
}

impl Area
{
    /// The same part with `times` as many points along each side.
    pub(crate) fn finer(self, times: usize) -> Self
    {
        return Self {
            step: self.step.map(|step| return step / counted(times.max(1))),
            width: self.width.saturating_mul(times),
            height: self.height.saturating_mul(times),
            ..self
        };
    }

    /// Where a place of the world lies, in points from the upper left corner.
    pub(crate) fn point(&self, [x, y]: [f32; 2]) -> [f32; 2]
    {
        return [(x - self.left) / self.step[0], (self.far - y) / self.step[1]];
    }

    /// The place in the world of the middle of a point.
    pub(crate) fn place(&self, column: usize, row: usize) -> [f32; 2]
    {
        return [self.left + (counted(column) + 0.5) * self.step[0], self.far - (counted(row) + 0.5) * self.step[1]];
    }

    /// How far the part reaches: the least and the greatest of both numbers.
    pub(crate) fn bounds(&self) -> [[f32; 2]; 2]
    {
        let right = self.left + counted(self.width) * self.step[0];
        let near = self.far - counted(self.height) * self.step[1];
        return [[self.left, near], [right, self.far]];
    }

    pub(crate) fn points(&self) -> usize
    {
        return self.width.saturating_mul(self.height);
    }

    /// A triangle can cross the whole picture without a single corner in it.
    /// Only reject it when all three lie beyond the same edge.
    pub(crate) fn could_cover(&self, [[a, b], [c, d], [e, f]]: [[f32; 2]; 3]) -> bool
    {
        let [[left, near], [right, far]] = self.bounds();
        return !(a < left && c < left && e < left
            || a > right && c > right && e > right
            || b < near && d < near && f < near
            || b > far && d > far && f > far);
    }

    /// Whether a circle in the world touches the part.
    pub(crate) fn is_touched(&self, [x, y]: [f32; 2], reach: f32) -> bool
    {
        let [[left, near], [right, far]] = self.bounds();
        return x + reach >= left && x - reach <= right && y + reach >= near && y - reach <= far;
    }
}

/// A count as a number with a point.
pub(crate) fn counted(count: usize) -> f32
{
    // cast: allow the sides of a picture are far below what an f32 holds exactly
    return count as f32;
}
