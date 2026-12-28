//! The logo of the program: three layers on a rounded square. The window draws it from
//! the same lines, so the title bar, the taskbar and the file in a folder show one sign.

mod program_file;

pub use self::program_file::program_resources;

/// The logo is described on a square of this side, and its corners are so round.
pub const SIDE: f32 = 28.0;
pub const CORNER: f32 = 8.0;

/// The layers stand in the middle, so large, described on a grid of their own.
pub const LAYERS_SIDE: f32 = 21.0;
const GRID: f32 = 24.0;
const LINE: f32 = 2.0;

/// Where the layers are small, a line is still so many pixels thick.
const LEAST_LINE: f32 = 1.3;

/// The square, and the lines on it.
pub const GROUND: [u8; 3] = [90, 169, 255];
pub const INK: [u8; 3] = [8, 20, 36];

/// The upper layer is whole, and closed; of the others the edge below it is seen.
pub const UPPER: &[[f32; 2]] = &[[12.0, 3.0], [21.0, 7.7], [12.0, 12.4], [3.0, 7.7]];
pub const MIDDLE: &[[f32; 2]] = &[[3.0, 12.2], [12.0, 16.9], [21.0, 12.2]];
pub const LOWER: &[[f32; 2]] = &[[3.0, 16.5], [12.0, 21.2], [21.0, 16.5]];

/// The logo with this many pixels on a side, from the upper left: red, green, blue and
/// how opaque each one is.
#[must_use]
pub fn pixels(side: u16) -> Vec<u8>
{
    let scale = f32::from(side) / SIDE;
    let half_line = (LINE * LAYERS_SIDE / GRID).max(LEAST_LINE / scale) / 2.0;
    let mut pixels = Vec::new();
    for row in 0..side
    {
        for column in 0..side
        {
            let at = [(f32::from(column) + 0.5) / scale, (f32::from(row) + 0.5) / scale];
            // An edge that goes through a pixel covers a part of it.
            let covered = |distance: f32| return (0.5 - distance * scale).clamp(0.0, 1.0);
            let ink = covered(from_the_layers(at) - half_line);
            let mixed = |ground: u8, ink_of: u8| return byte(f32::from(ground) + (f32::from(ink_of) - f32::from(ground)) * ink);
            let [red, green, blue] = GROUND;
            let [ink_red, ink_green, ink_blue] = INK;
            pixels.extend([mixed(red, ink_red), mixed(green, ink_green), mixed(blue, ink_blue), byte(255.0 * covered(from_the_square(at)))]);
        }
    }
    return pixels;
}

fn byte(value: f32) -> u8
{
    // cast: allow it is within a byte, and between two numbers the nearer one is meant
    return value.round().clamp(0.0, 255.0) as u8;
}

/// How far outside the rounded square this is; less than nothing within it.
fn from_the_square([x, y]: [f32; 2]) -> f32
{
    let beyond = |at: f32| return (at - SIDE / 2.0).abs() - (SIDE / 2.0 - CORNER);
    let (across, down) = (beyond(x), beyond(y));
    return across.max(0.0).hypot(down.max(0.0)) + across.max(down).min(0.0) - CORNER;
}

/// How far this is from the nearest line of the layers.
fn from_the_layers([x, y]: [f32; 2]) -> f32
{
    let edge = (SIDE - LAYERS_SIDE) / 2.0;
    let on_grid = |at: f32| return (at - edge) * GRID / LAYERS_SIDE;
    let at = [on_grid(x), on_grid(y)];
    let closing = UPPER.last().zip(UPPER.first());
    let lines = [UPPER, MIDDLE, LOWER].into_iter().flat_map(|path| return path.iter().zip(path.iter().skip(1))).chain(closing);
    let nearest = lines.map(|(from, to)| return from_a_line(at, *from, *to)).fold(f32::MAX, f32::min);
    return nearest * LAYERS_SIDE / GRID;
}

fn from_a_line([x, y]: [f32; 2], [from_x, from_y]: [f32; 2], [to_x, to_y]: [f32; 2]) -> f32
{
    let (along_x, along_y) = (to_x - from_x, to_y - from_y);
    let length = along_x.mul_add(along_x, along_y * along_y);
    let share = ((x - from_x).mul_add(along_x, (y - from_y) * along_y) / length).clamp(0.0, 1.0);
    return (x - from_x - along_x * share).hypot(y - from_y - along_y * share);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The colour in the middle of this place on the grid of 28, and how opaque it is.
    fn pixel(side: u16, x: f32, y: f32) -> Vec<u8>
    {
        let scale = f32::from(side) / SIDE;
        // cast: allow the places asked for lie within the picture
        let (column, row) = ((x * scale) as usize, (y * scale) as usize);
        let at = row.saturating_mul(usize::from(side)).saturating_add(column).saturating_mul(4);
        return pixels(side).into_iter().skip(at).take(4).collect();
    }

    #[test]
    fn the_logo_is_a_rounded_square_with_layers_at_every_size()
    {
        for side in [16, 20, 24, 32, 48, 64, 256]
        {
            assert_eq!(pixels(side).len(), usize::from(side).saturating_mul(usize::from(side)).saturating_mul(4));
            assert_eq!(pixel(side, 0.0, 0.0).last(), Some(&0), "{side}: nothing is outside the round corner");
            assert_eq!(pixel(side, 3.0, 14.0), [90, 169, 255, 255], "{side}: the ground beside the layers");
            // The lowest corner of the last layer, which even the smallest one has to show.
            let ink = pixel(side, 14.0, (SIDE - LAYERS_SIDE) / 2.0 + 21.2 * LAYERS_SIDE / GRID);
            assert!(ink.first().is_some_and(|red| return *red < 50), "{side}: the line is dark there, not {ink:?}");
        }
    }
}
