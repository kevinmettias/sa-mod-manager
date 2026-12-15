#![cfg_attr(not(test), allow(dead_code))]
//! The world-to-image transform: bounds fallback or fitted calibration pairs.

use crate::prelude::AppError;
use super::schema::TransformSpec;

/// A separable affine transform: `u = sx * x + ox`, `v = sy * y + oy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MapTransform
{
    pub sx: f64,
    pub ox: f64,
    pub sy: f64,
    pub oy: f64,
}

impl MapTransform
{
    /// Build the transform from package bounds/calibration and image size.
    pub(crate) fn fit(
        spec: &TransformSpec,
        image_width: f64,
        image_height: f64,
    ) -> Result<Self, AppError>
    {
        if spec.calibration.len() >= 2
        {
            return fit_calibration(spec);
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
        let sx = image_width / span_x;
        let ox = -min_x * sx;
        let (sy, oy) = if spec.image_y_down
        {
            let sy = -image_height / span_y;
            (sy, max_y * -sy)
        }
        else
        {
            let sy = image_height / span_y;
            (sy, -min_y * sy)
        };
        return Ok(Self { sx, ox, sy, oy });
    }

    /// Project a world point to image pixel coordinates.
    pub(crate) fn world_to_pixel(&self, world: [f64; 2]) -> [f64; 2]
    {
        return [
            self.sx * world[0] + self.ox,
            self.sy * world[1] + self.oy,
        ];
    }

    /// Project an image pixel coordinate back to the world.
    pub(crate) fn pixel_to_world(&self, pixel: [f64; 2]) -> Result<[f64; 2], AppError>
    {
        if self.sx.total_cmp(&0.0) == std::cmp::Ordering::Equal
            || self.sy.total_cmp(&0.0) == std::cmp::Ordering::Equal
        {
            return Err(AppError::Tool(
                "map transform is singular and cannot be inverted".to_string(),
            ));
        }
        return Ok([
            (pixel[0] - self.ox) / self.sx,
            (pixel[1] - self.oy) / self.sy,
        ]);
    }
}

fn fit_calibration(spec: &TransformSpec) -> Result<MapTransform, AppError>
{
    let points = &spec.calibration;
    let count = points.len() as f64;
    let mut sum_world_x = 0.0;
    let mut sum_pixel_u = 0.0;
    let mut sum_x_times_u = 0.0;
    let mut sum_x_squared = 0.0;
    let mut sum_world_y = 0.0;
    let mut sum_pixel_v = 0.0;
    let mut sum_y_times_v = 0.0;
    let mut sum_y_squared = 0.0;
    for point in points
    {
        sum_world_x += point.world[0];
        sum_pixel_u += point.pixel[0];
        sum_x_times_u += point.world[0] * point.pixel[0];
        sum_x_squared += point.world[0] * point.world[0];
        sum_world_y += point.world[1];
        sum_pixel_v += point.pixel[1];
        sum_y_times_v += point.world[1] * point.pixel[1];
        sum_y_squared += point.world[1] * point.world[1];
    }
    let denominator_x = count * sum_x_squared - sum_world_x * sum_world_x;
    let denominator_y = count * sum_y_squared - sum_world_y * sum_world_y;
    if denominator_x.total_cmp(&0.0) == std::cmp::Ordering::Equal
        || denominator_y.total_cmp(&0.0) == std::cmp::Ordering::Equal
    {
        return Err(AppError::Usage(
            "map calibration points are degenerate on an axis".to_string(),
        ));
    }
    let sx = (count * sum_x_times_u - sum_world_x * sum_pixel_u) / denominator_x;
    let ox = (sum_pixel_u - sx * sum_world_x) / count;
    let sy = (count * sum_y_times_v - sum_world_y * sum_pixel_v) / denominator_y;
    let oy = (sum_pixel_v - sy * sum_world_y) / count;
    return Ok(MapTransform { sx, ox, sy, oy });
}
