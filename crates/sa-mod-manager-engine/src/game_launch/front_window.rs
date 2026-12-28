//! Which part of the screen the window in front takes: a game that fills the screen lies
//! over the manager's own window, which then has nobody to draw for.

/// The left, upper, right and lower side of something on the screen, in its pixels.
type Sides = [f64; 4];

/// Whether the window the user works with lies over all of this area.
#[must_use]
pub fn is_behind_front_window(area: Sides) -> bool
{
    return front_window().is_some_and(|front| return is_within(area, front));
}

fn is_within([left, upper, right, lower]: Sides, [front_left, front_upper, front_right, front_lower]: Sides) -> bool
{
    return front_left <= left && front_upper <= upper && front_right >= right && front_lower >= lower;
}

#[cfg(not(windows))]
fn front_window() -> Option<Sides>
{
    return None;
}

#[cfg(windows)]
fn front_window() -> Option<Sides>
{
    use std::os::raw::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowRect(window: *mut c_void, sides: *mut [i32; 4]) -> i32;
    }

    // SAFETY: takes nothing, and returns null when no window is in front.
    let window = unsafe { GetForegroundWindow() };
    let mut sides = [0; 4];
    // SAFETY: the system checks the window, and writes the four numbers of its `RECT`.
    let is_told = !window.is_null() && unsafe { GetWindowRect(window, &mut sides) } != 0;
    return is_told.then(|| return sides.map(f64::from));
}

#[cfg(test)]
mod tests
{
    use super::is_within;

    #[test]
    fn a_window_is_covered_when_no_side_of_it_shows()
    {
        let screen = [0.0, 0.0, 2560.0, 1440.0];
        assert!(is_within([100.0, 100.0, 900.0, 700.0], screen) && is_within(screen, screen));
        assert!(!is_within([-1.0, 100.0, 900.0, 700.0], screen), "it stands out to the left");
        assert!(!is_within([2600.0, 0.0, 3000.0, 700.0], screen), "it is on another screen");
    }
}
