//! `phone`: the map on a phone or tablet while the game runs, without the
//! manager's window on the PC. It serves the same page as the Map tab's phone
//! card, follows the newest save of a profile (or one named save), and reads
//! where the player is from a running game whose package says how.

use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use crate::prelude::{AppError, PathBuf};
use crate::ui::{PHONE_MAP_STEP, PhoneMapRequest, PhoneMapSession, own_address, qr_code};
use super::{GAME_FLAG, default_game_root_path, game_flag_value, usage_error};

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
struct PhoneArguments
{
    game: Option<PathBuf>,
    profile: Option<String>,
    save: Option<PathBuf>,
    /// Answer only this PC, also when it is in no home network.
    local: bool,
    /// End when this process ends: the Steam launch prompt passes its own id.
    stop_with: Option<u32>,
}

pub(super) fn handle_phone_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = parse_phone_arguments(arguments)?;
    let game_root = arguments.game.unwrap_or_else(default_game_root_path);
    let address = if arguments.local
    {
        Ipv4Addr::LOCALHOST
    }
    else
    {
        own_address().ok_or_else(|| {
            return AppError::Usage(
                "this PC is in no home network now; connect it to your Wi-Fi, or pass --local to open the page for this PC alone"
                    .to_string(),
            );
        })?
    };
    let stop_ticks = arguments.stop_with.map(|pid| return (pid, crate::game_launch::program_start_ticks(pid)));
    let mut session = PhoneMapSession::open(PhoneMapRequest {
        game_root: game_root.clone(),
        profile: arguments.profile,
        save: arguments.save,
        address,
    })?;
    println!("Phone map for {}: {}", session.title(), session.address());
    print_qr(&session.address());
    println!("Keep this window open while you play. Nothing can be changed from the phone. Press Ctrl+C to stop.");
    let mut told_error: Option<String> = None;
    loop
    {
        if let Some((pid, ticks)) = stop_ticks
            && !crate::game_launch::is_program_running_as(pid, ticks)
        {
            break;
        }
        session.step();
        let error = session.error().map(str::to_string);
        if error != told_error
        {
            if let Some(message) = &error
            {
                eprintln!("phone: waiting for a save: {message}");
            }
            else if told_error.is_some()
            {
                println!("phone: the save was read; the phone map is up to date.");
            }
            told_error = error;
        }
        std::thread::sleep(PHONE_MAP_STEP);
    }
    return Ok(());
}

/// The code as blocks a terminal shows in black and white, so a camera can read it.
fn print_qr(address: &str)
{
    let Some(code) = qr_code(address) else
    {
        return;
    };
    let rim = 4_usize;
    let side = code.side().saturating_add(rim.saturating_mul(2));
    let dark: BTreeSet<[usize; 2]> = code
        .dark_squares()
        .filter_map(|[column, row]| return Some([column.checked_add(rim)?, row.checked_add(rim)?]))
        .collect();
    for row in 0..side
    {
        let mut line = String::new();
        for column in 0..side
        {
            line.push_str(if dark.contains(&[column, row]) { "\x1b[40m  " } else { "\x1b[47m  " });
        }
        line.push_str("\x1b[0m");
        println!("{line}");
    }
}

fn parse_phone_arguments(arguments: Vec<String>) -> Result<PhoneArguments, AppError>
{
    let mut game = None;
    let mut profile = None;
    let mut save: Option<PathBuf> = None;
    let mut local = false;
    let mut stop_with = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--profile" => profile = Some(iter.next().ok_or_else(|| return usage_error("--profile requires a profile name"))?),
            "--save" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--save requires a save file"));
                };
                if save.is_some()
                {
                    return Err(usage_error("phone takes at most one save file"));
                }
                save = Some(PathBuf::from(value));
            }
            "--local" => local = true,
            "--stop-with" =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error("--stop-with requires the id of a process"));
                };
                let pid = value.parse::<u32>().map_err(|_| return usage_error("--stop-with requires the id of a process"))?;
                stop_with = Some(pid);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if save.is_some()
                {
                    return Err(usage_error("phone takes at most one save file"));
                }
                save = Some(PathBuf::from(other));
            }
        }
    }
    return Ok(PhoneArguments { game, profile, save, local, stop_with });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn args(parts: &[&str]) -> Vec<String>
    {
        return parts.iter().map(|part| return (*part).to_owned()).collect();
    }

    #[test]
    fn the_options_name_the_game_profile_and_save()
    {
        let parsed = parse_phone_arguments(args(&[
            "--game",
            r"C:\Games\GTA V",
            "--profile",
            "Night",
            "--save",
            "slot.b",
            "--local",
            "--stop-with",
            "1234",
        ]))
        .expect("phone arguments parse");
        assert_eq!(parsed.game.as_deref(), Some(std::path::Path::new(r"C:\Games\GTA V")));
        assert_eq!(parsed.profile.as_deref(), Some("Night"));
        assert_eq!(parsed.save.as_deref(), Some(std::path::Path::new("slot.b")));
        assert!(parsed.local);
        assert_eq!(parsed.stop_with, Some(1234));
        let positional = parse_phone_arguments(args(&["slot.b"])).expect("a save file alone");
        assert_eq!(positional.save.as_deref(), Some(std::path::Path::new("slot.b")));
    }

    #[test]
    fn a_wrong_option_is_refused()
    {
        for wrong in [
            &["--save"][..],
            &["--save", "one.b", "--save", "two.b"],
            &["one.b", "two.b"],
            &["--profile"],
            &["--stop-with"],
            &["--stop-with", "me"],
            &["--bogus"],
        ]
        {
            assert!(parse_phone_arguments(args(wrong)).is_err(), "{wrong:?}");
        }
    }
}
