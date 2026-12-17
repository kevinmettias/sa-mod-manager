//! The windows the Steam launch prompt opens through the manager: the launch choice and the error report, drawn in the manager's own style with text that can be selected and copied.

mod choice_window;
mod error_window;
mod progress_window;
mod window_style;

pub(crate) use choice_window::{LaunchChoiceRequest, run_launch_choice};
pub(crate) use error_window::{LaunchErrorReport, run_launch_error};
pub(crate) use progress_window::{BuildProgressRequest, run_with_build_progress};
