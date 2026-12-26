//! `ui`: open the desktop manager window, including the Steam launch prompt
//! and the developer's off-screen picture of one tab.

use crate::prelude::{AppError, PathBuf};
use crate::ui::CaptureRequest;
use super::{optional_explicit_game_root_from_arguments, usage_error};

/// `ui --steam-prompt`: the Steam launch shim opens the window to choose what
/// to play.
pub(super) const STEAM_PROMPT_FLAG: &str = "--steam-prompt";

/// The exit code of a window the Steam prompt opened when its Play was used:
/// launch the active profile. The shim's `PLAY_ACTIVE_PROFILE_EXIT_CODE` must
/// equal it; "SA" in ASCII, so no error or crash code is mistaken for it.
pub(super) const STEAM_PROMPT_PLAY_EXIT_CODE: i32 = 0x5341;

/// `ui --screenshot <file.png>`: write what one tab draws to a PNG, off the
/// screen and without taking the focus.
const SCREENSHOT_FLAG: &str = "--screenshot";

const TAB_FLAG: &str = "--tab";

const SIZE_FLAG: &str = "--size";

const VIEW_FLAG: &str = "--view";

pub(super) fn handle_ui_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.iter().any(|argument| return argument == SCREENSHOT_FLAG)
    {
        let (request, arguments) = capture_request(arguments)?;
        return crate::ui::run_ui_capture(optional_explicit_game_root_from_arguments(arguments)?, request);
    }
    let opener = if arguments.iter().any(|argument| argument == STEAM_PROMPT_FLAG) {
        crate::ui::UiOpener::SteamPrompt
    } else {
        crate::ui::UiOpener::User
    };
    let arguments = arguments
        .into_iter()
        .filter(|argument| argument != STEAM_PROMPT_FLAG)
        .collect();
    let game_root = optional_explicit_game_root_from_arguments(arguments)?;
    if crate::ui::run_ui(game_root, opener, None)? == crate::ui::UiClosed::PlayActiveProfile
    {
        std::process::exit(STEAM_PROMPT_PLAY_EXIT_CODE);
    }
    return Ok(());
}

/// Split the picture's own flags from the arguments that name the game.
fn capture_request(arguments: Vec<String>) -> Result<(CaptureRequest, Vec<String>), AppError>
{
    let mut request = CaptureRequest {
        output: PathBuf::new(),
        tab: None,
        size: None,
        view: Vec::new(),
    };
    let mut rest = Vec::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next()
    {
        if !matches!(argument.as_str(), SCREENSHOT_FLAG | TAB_FLAG | SIZE_FLAG | VIEW_FLAG)
        {
            rest.push(argument);
            continue;
        }
        let Some(value) = arguments.next() else
        {
            return Err(usage_error(&format!("{argument} requires a value")));
        };
        match argument.as_str()
        {
            SCREENSHOT_FLAG => request.output = PathBuf::from(value),
            TAB_FLAG => request.tab = Some(value),
            SIZE_FLAG => request.size = Some(window_size(&value)?),
            _ => request.view.push(view_setting(&value)?),
        }
    }
    return Ok((request, rest));
}

fn window_size(value: &str) -> Result<[f32; 2], AppError>
{
    return value
        .split_once('x')
        .and_then(|(width, height)| return Some([width.parse().ok()?, height.parse().ok()?]))
        .ok_or_else(|| return usage_error(&format!("{SIZE_FLAG} needs WIDTHxHEIGHT, not `{value}`")));
}

fn view_setting(value: &str) -> Result<(String, String), AppError>
{
    return value
        .split_once('=')
        .map(|(key, value)| return (key.to_string(), value.to_string()))
        .ok_or_else(|| return usage_error(&format!("{VIEW_FLAG} needs key=value, not `{value}`")));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn words(line: &str) -> Vec<String>
    {
        return line.split_whitespace().map(str::to_string).collect();
    }

    #[test]
    fn a_picture_takes_its_own_flags_and_leaves_the_games()
    {
        let (request, rest) = capture_request(words(
            "--game X:/game --screenshot out.png --tab map --size 1280x720 --view zoom=4 --view search=a=b",
        ))
        .expect("a complete request");
        assert_eq!(rest, words("--game X:/game"));
        assert_eq!(request.output, PathBuf::from("out.png"));
        assert_eq!(request.tab.as_deref(), Some("map"));
        assert_eq!(request.size, Some([1280.0, 720.0]));
        assert_eq!(
            request.view,
            [("zoom".to_string(), "4".to_string()), ("search".to_string(), "a=b".to_string())]
        );
    }

    #[test]
    fn an_incomplete_picture_request_is_refused()
    {
        for line in ["--screenshot", "--screenshot a.png --size wide", "--screenshot a.png --view zoom"]
        {
            assert!(capture_request(words(line)).is_err(), "{line}");
        }
    }
}
