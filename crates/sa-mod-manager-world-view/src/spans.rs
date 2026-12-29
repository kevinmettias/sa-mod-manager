//! Which points a triangle covers, row by row. Two triangles that share a side share no
//! point and leave none out between them.

/// A value that changes evenly over the picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slope
{
    /// Its value at the upper left corner of the picture.
    start: f32,
    right: f32,
    down: f32,
}

impl Slope
{
    /// Its value in the middle of a point.
    pub(crate) fn at(&self, column: f32, row: f32) -> f32
    {
        return self.start + (column + 0.5) * self.right + (row + 0.5) * self.down;
    }

    /// How much it grows from one point to the next in a row.
    pub(crate) fn right(&self) -> f32
    {
        return self.right;
    }
}

/// A triangle in the picture, ready to say how something changes over it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Triangle
{
    corners: [[f32; 2]; 3],
    /// Twice the area it covers, with a sign for which way around it goes.
    double_area: f32,
}

/// A triangle that covers less than this many points is seen from its edge.
const LEAST_AREA: f32 = 1.0e-5;

impl Triangle
{
    /// `None` for one that is seen from its edge, as a wall is from above.
    pub(crate) fn new(corners: [[f32; 2]; 3]) -> Option<Self>
    {
        let [[x0, y0], [x1, y1], [x2, y2]] = corners;
        let double_area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        return (double_area.abs() > LEAST_AREA).then_some(Self { corners, double_area });
    }

    /// How many points it covers.
    pub(crate) fn area(&self) -> f32
    {
        return self.double_area.abs() / 2.0;
    }

    /// What has these values at the three corners.
    pub(crate) fn slope(&self, [v0, v1, v2]: [f32; 3]) -> Slope
    {
        let [[x0, y0], [x1, y1], [x2, y2]] = self.corners;
        let right = ((v1 - v0) * (y2 - y0) - (v2 - v0) * (y1 - y0)) / self.double_area;
        let down = ((v2 - v0) * (x1 - x0) - (v1 - v0) * (x2 - x0)) / self.double_area;
        return Slope { start: v0 - x0 * right - y0 * down, right, down };
    }

    /// Calls `each` with every row that has points of the triangle, and with the first
    /// of these and the one after the last.
    pub(crate) fn rows(&self, [width, height]: [usize; 2], mut each: impl FnMut(usize, std::ops::Range<usize>))
    {
        let [[_, y0], [_, y1], [_, y2]] = self.corners;
        let first = first_middle(y0.min(y1).min(y2), height);
        let end = first_middle(y0.max(y1).max(y2), height);
        for row in first..end
        {
            let middle = super::area::counted(row) + 0.5;
            let (mut from, mut to) = (f32::MAX, f32::MIN);
            for side in self.sides()
            {
                if let Some(at) = crossing(side, middle)
                {
                    from = from.min(at);
                    to = to.max(at);
                }
            }
            let covered = first_middle(from, width)..first_middle(to, width);
            if !covered.is_empty()
            {
                each(row, covered);
            }
        }
    }

    fn sides(&self) -> [[[f32; 2]; 2]; 3]
    {
        let [first, second, third] = self.corners;
        return [[first, second], [second, third], [third, first]];
    }
}

/// The first point whose middle does not lie before `at`.
fn first_middle(at: f32, count: usize) -> usize
{
    // cast: allow a number below zero becomes zero, and one too large the count
    return ((at - 0.5).ceil().max(0.0) as usize).min(count);
}

/// Where a side of the triangle crosses the middle of a row. It is always reckoned from
/// its upper end, so that both triangles beside it find the same.
fn crossing([one, other]: [[f32; 2]; 2], middle: f32) -> Option<f32>
{
    let ([upper_x, upper_y], [lower_x, lower_y]) = if one[1] <= other[1] { (one, other) } else { (other, one) };
    let is_crossed = upper_y <= middle && middle < lower_y;
    return is_crossed.then(|| return upper_x + (middle - upper_y) * (lower_x - upper_x) / (lower_y - upper_y));
}
