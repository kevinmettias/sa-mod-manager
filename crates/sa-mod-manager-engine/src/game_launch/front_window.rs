//! Which part of the screen the window in front takes: a game that fills the screen lies
//! over the manager's own window, which then has nobody to draw for. And whether the game
//! left the screen: one that has the whole screen for itself minimizes as soon as another
//! window comes to the front.

use std::path::Path;

/// The left, upper, right and lower side of something on the screen, in its pixels.
type Sides = [f64; 4];

/// Whether the window the user works with lies over all of this area.
#[must_use]
pub fn is_behind_front_window(area: Sides) -> bool
{
    return front_window().is_some_and(|front| return is_within(area, front));
}

/// Whether an install's game runs and everything it shows is minimized.
#[must_use]
pub fn is_install_minimized(game_root: &Path) -> bool
{
    return are_all_minimized(&main_windows_of(game_root));
}

/// Bring the game of an install back to the front, also one that is minimized. Says whether
/// it shows a window that can come.
pub fn bring_install_to_front(game_root: &Path) -> bool
{
    #[cfg(windows)]
    return super::winproc::bring_to_front(&super::running_install_programs(game_root));
    #[cfg(not(windows))]
    return !main_windows_of(game_root).is_empty();
}

/// A game that shows no window yet is only starting.
fn are_all_minimized(windows: &[bool]) -> bool
{
    return !windows.is_empty() && windows.iter().all(|is_minimized| return *is_minimized);
}

#[cfg(not(windows))]
fn main_windows_of(_game_root: &Path) -> Vec<bool>
{
    return Vec::new();
}

#[cfg(windows)]
fn main_windows_of(game_root: &Path) -> Vec<bool>
{
    let programs = super::running_install_programs(game_root);
    return if programs.is_empty() { Vec::new() } else { super::winproc::main_windows_minimized(&programs) };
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
    use super::{are_all_minimized, bring_install_to_front, is_within};

    #[test]
    fn a_window_is_covered_when_no_side_of_it_shows()
    {
        let screen = [0.0, 0.0, 2560.0, 1440.0];
        assert!(is_within([100.0, 100.0, 900.0, 700.0], screen) && is_within(screen, screen));
        assert!(!is_within([-1.0, 100.0, 900.0, 700.0], screen), "it stands out to the left");
        assert!(!is_within([2600.0, 0.0, 3000.0, 700.0], screen), "it is on another screen");
    }

    #[test]
    fn a_game_is_away_when_all_it_shows_is_minimized()
    {
        assert!(are_all_minimized(&[true]) && are_all_minimized(&[true, true]));
        assert!(!are_all_minimized(&[true, false]), "one of its windows is still on the screen");
        assert!(!are_all_minimized(&[]), "it shows nothing yet");
        assert!(!bring_install_to_front(std::path::Path::new("no such game")), "there is nothing to bring");
    }
}
