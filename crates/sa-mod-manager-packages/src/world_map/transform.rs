#![cfg_attr(not(test), allow(dead_code))]
//! The world-to-image transform: bounds fallback, scale/offset from two
//! calibration pairs, or a full affine fit from three or more pairs.

use crate::prelude::AppError;
use super::schema::{CalibrationPoint, TransformSpec};

/// A 2D affine transform: `u = a*x + b*y + c`, `v = d*x + e*y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapTransform
{
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl MapTransform
{
    /// Build the transform from package bounds/calibration and image size.
    pub fn fit(
        spec: &TransformSpec,
        image_width: f64,
        image_height: f64,
    ) -> Result<Self, AppError>
    {
        if spec.calibration.len() >= 2
        {
            return Self::from_pairs(&spec.calibration);
        }
        let Some((minimum, maximum)) = spec.bounds else
        {
            return Err(AppError::Usage(
                "map transform is uncalibrated: no world bounds or calibration pairs are supplied"
                    .to_string(),
            ));
        };
        let min_x = minimum[0];
        let min_y = minimum[1];
        let max_x = maximum[0];
        let max_y = maximum[1];
        let span_x = max_x - min_x;
        let span_y = max_y - min_y;
        if span_x.total_cmp(&0.0) == std::cmp::Ordering::Equal
            || span_y.total_cmp(&0.0) == std::cmp::Ordering::Equal
            || image_width.total_cmp(&0.0) == std::cmp::Ordering::Equal
            || image_height.total_cmp(&0.0) == std::cmp::Ordering::Equal
        {
            return Err(AppError::Usage(
                "map transform bounds and image size must be non-zero".to_string(),
            ));
        }
        let a = image_width / span_x;
        let c = -min_x * a;
        let (e, f) = if spec.image_y_down
        {
            let e = -image_height / span_y;
            (e, max_y * -e)
        }
        else
        {
            let e = image_height / span_y;
            (e, -min_y * e)
        };
        return Ok(Self { a, b: 0.0, c, d: 0.0, e, f });
    }

    /// Build the transform from calibration pairs alone: scale and offset from
    /// two, a full affine fit from more. Pairs that do not span the map in both
    /// directions fit no transform.
    pub fn from_pairs(pairs: &[CalibrationPoint]) -> Result<Self, AppError>
    {
        return if pairs.len() >= 3 { fit_affine(pairs) } else { fit_two_points(pairs) };
    }

    /// Project a world point to image pixel coordinates.
    pub fn world_to_pixel(&self, world: [f64; 2]) -> [f64; 2]
    {
        return [
            self.a * world[0] + self.b * world[1] + self.c,
            self.d * world[0] + self.e * world[1] + self.f,
        ];
    }

    /// Project an image pixel coordinate back to the world.
    pub fn pixel_to_world(&self, pixel: [f64; 2]) -> Result<[f64; 2], AppError>
    {
        let determinant = self.a * self.e - self.b * self.d;
        if determinant.total_cmp(&0.0) == std::cmp::Ordering::Equal
        {
            return Err(AppError::Tool(
                "map transform is singular and cannot be inverted".to_string(),
            ));
        }
        let du = pixel[0] - self.c;
        let dv = pixel[1] - self.f;
        return Ok([
            (du * self.e - self.b * dv) / determinant,
            (self.a * dv - self.d * du) / determinant,
        ]);
    }
}

fn fit_two_points(points: &[CalibrationPoint]) -> Result<MapTransform, AppError>
{
    let (Some(first), Some(second)) = (points.first().copied(), points.get(1).copied()) else
    {
        return Err(AppError::Usage("calibration needs two pairs".to_string()));
    };
    let dx = second.world[0] - first.world[0];
    let dy = second.world[1] - first.world[1];
    let du = second.pixel[0] - first.pixel[0];
    let dv = second.pixel[1] - first.pixel[1];
    // Places in one line of the world give no scale, and pixels in one column or
    // row would draw the whole map as a line.
    if [dx, dy, du, dv].iter().any(|apart| return apart.total_cmp(&0.0) == std::cmp::Ordering::Equal)
    {
        return Err(AppError::Usage(
            "map calibration points must differ on both world axes, and in the column and the row of their pixels"
                .to_string(),
        ));
    }
    let a = du / dx;
    let e = dv / dy;
    let c = first.pixel[0] - a * first.world[0];
    let f = first.pixel[1] - e * first.world[1];
    return Ok(MapTransform { a, b: 0.0, c, d: 0.0, e, f });
}

fn fit_affine(points: &[CalibrationPoint]) -> Result<MapTransform, AppError>
{
    let u = fit_pixel_axis(points, |point| return point.pixel[0])?;
    let v = fit_pixel_axis(points, |point| return point.pixel[1])?;
    // Pixels on one line fit as well, and would draw the whole map as that line.
    // They give no way back to the world, and so are found by looking for it.
    let back: Vec<CalibrationPoint> =
        points.iter().map(|point| return CalibrationPoint { world: point.pixel, pixel: point.world }).collect();
    fit_pixel_axis(&back, |point| return point.pixel[0])?;
    return Ok(MapTransform {
        a: u[0],
        b: u[1],
        c: u[2],
        d: v[0],
        e: v[1],
        f: v[2],
    });
}

/// The least-squares fit of one pixel axis over the world position.
fn fit_pixel_axis(
    points: &[CalibrationPoint],
    pixel_axis: impl Fn(&CalibrationPoint) -> f64,
) -> Result<[f64; 3], AppError>
{
    let mut normal = [[0.0f64; 4]; 3];
    for point in points
    {
        let [x, y] = point.world;
        let known = [x, y, 1.0, pixel_axis(point)];
        for (row, basis) in normal.iter_mut().zip([x, y, 1.0])
        {
            for (sum, value) in row.iter_mut().zip(known)
            {
                *sum += basis * value;
            }
        }
    }
    return solve_three(normal);
}

/// The share of a sum of squares that must be left once the other coordinates
/// are taken out. Points on one line leave only rounding, near 1e-16 of it.
const SMALLEST_PIVOT_SHARE: f64 = 1e-10;

/// Solve the normal equations of a fit, one per row with its right-hand side
/// last. The diagonal holds sums of squares, the scale each pivot is held to.
fn solve_three(mut rows: [[f64; 4]; 3]) -> Result<[f64; 3], AppError>
{
    let scales = [rows[0][0], rows[1][1], rows[2][2]];
    for (column, scale) in scales.into_iter().enumerate()
    {
        let entry = |row: &[f64; 4]| return row.get(column).copied().unwrap_or_default();
        let largest = rows
            .iter()
            .copied()
            .enumerate()
            .skip(column)
            .reduce(|best, next| {
                return if entry(&next.1).abs() > entry(&best.1).abs() { next } else { best };
            })
            .filter(|(_, row)| return entry(row).abs() > scale * SMALLEST_PIVOT_SHARE);
        let Some((pivot, mut pivot_row)) = largest else
        {
            return Err(AppError::Usage(
                "map calibration points are degenerate and cannot fit an affine transform"
                    .to_string(),
            ));
        };
        rows.swap(column, pivot);
        let divisor = entry(&pivot_row);
        for value in pivot_row.iter_mut().skip(column)
        {
            *value /= divisor;
        }
        for (index, row) in rows.iter_mut().enumerate()
        {
            if index == column
            {
                *row = pivot_row;
                continue;
            }
            let factor = entry(row);
            for (value, pivot_value) in row.iter_mut().zip(pivot_row).skip(column)
            {
                *value -= factor * pivot_value;
            }
        }
    }
    return Ok([rows[0][3], rows[1][3], rows[2][3]]);
}
