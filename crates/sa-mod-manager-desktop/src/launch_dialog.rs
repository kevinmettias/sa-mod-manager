//! The windows the Steam launch prompt opens through the manager: the launch choice and the error report, drawn in the manager's own style with text that can be selected and copied.

mod banner;
mod choice_window;
mod error_window;
mod profiles_at_hand;
mod progress_window;
mod window_style;

pub(crate) use profiles_at_hand::{ProfilesAtHand, last_time_played, mods_told};
pub use choice_window::{LaunchChoiceRequest, run_launch_choice};
pub use error_window::{LaunchErrorReport, run_launch_error};
pub use progress_window::{BuildProgressRequest, run_with_build_progress};
