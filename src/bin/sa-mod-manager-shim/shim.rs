//! The Windows Steam launch shim: asks how to launch the game, then starts it
//! unmodded, opens the manager window, or launches the active profile.

mod win32;
mod configuration;
mod resolved_command;
mod manager_state;
mod dry_run_plan;
mod vanilla_launch;
mod manager_window;
mod outside_steam;
mod play_signal;
mod last_profile_launch;
mod error_dialog;
mod job_guard;
mod choice_dialog;
mod dialog_template;
mod launch_log;
mod steam_record;

use self::win32::{
    Hwnd, Handle, WM_INITDIALOG, WM_COMMAND, WM_CLOSE, SM_CXSCREEN, SM_CYSCREEN, CREATE_NO_WINDOW, MB_OK,
    MB_ICONERROR, MB_SETFOREGROUND, MB_TOPMOST, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE, WS_POPUP, WS_CAPTION,
    WS_SYSMENU, WS_CHILD, WS_VISIBLE, WS_TABSTOP, DS_MODALFRAME, SS_LEFT, BS_PUSHBUTTON, Rect, SystemTime,
    JobExtendedLimitInformation,
};
use self::configuration::{Choice, Configuration, parse_choice, parse_configuration};
use self::resolved_command::{ResolvedCommand, resolve_command};
use self::manager_state::{has_pending_journal, read_active_profile, profile_display_name};
use self::dry_run_plan::print_plan;
use self::vanilla_launch::run_vanilla;
use self::manager_window::{open_map_beside, run_last_profile_with_map, run_manager, start_phone};
#[cfg(test)]
use self::manager_window::{PLAY_ACTIVE_PROFILE_EXIT_CODE, ask_manager_window};
use self::last_profile_launch::run_last_profile;
#[cfg(test)]
use self::last_profile_launch::{launch_active_profile, launch_error_text};
use self::error_dialog::{fail, show_error};
#[cfg(test)]
use self::error_dialog::is_error_shown_in_manager;
use self::job_guard::JobGuard;
use self::choice_dialog::{BUTTON_NO_MODS, BUTTON_NO_MODS_MAP, BUTTON_NO_MODS_PHONE, BUTTON_MANAGER, BUTTON_LAST, BUTTON_LAST_PHONE, PromptContent, show_dialog};
#[cfg(test)]
use self::choice_dialog::{choose_in_manager, window_choice};
use self::dialog_template::dialog_template;
use self::launch_log::append_log;
use self::steam_record::note_start;
#[cfg(test)]
use self::launch_log::{LOG_FILE, log_directory};

pub(super) fn run() -> i32
{
    let configuration = match parse_configuration(std::env::args().skip(1).collect())
    {
        Ok(configuration) => configuration,
        Err(error) => return fail(None, &error),
    };
    let resolved = match resolve_command(&configuration)
    {
        Ok(resolved) => resolved,
        Err(error) => return fail(Some(&configuration), &error),
    };
    let active_profile = read_active_profile(&configuration.game_root);
    let active_profile_label = active_profile
        .as_deref()
        .map(|profile| profile_display_name(&configuration.game_root, profile));
    if configuration.dry_run
    {
        print_plan(&configuration, &resolved, active_profile.as_deref());
        return 0;
    }
    // Steam counts this process and everything it starts as the game; the
    // log shows which process ran when, for a session Steam did not end.
    append_log(&format!(
        "started for {} with `{}`",
        configuration.game_root.display(),
        configuration.command.join(" ")
    ));
    let choice = match configuration.choice
    {
        Some(choice) => choice,
        None =>
        {
            let content = PromptContent {
                profile: active_profile_label.as_deref(),
                is_run_pending: has_pending_journal(&configuration.game_root),
            };
            match show_dialog(&configuration, &content)
            {
                Some(choice) => choice,
                None =>
                {
                    append_log("the dialog was closed; nothing launched");
                    note_start(&configuration);
                    return 0;
                }
            }
        }
    };
    append_log(&format!("choice: {choice:?}"));
    let is_noted_by_the_launch = matches!(choice, Choice::LastProfile | Choice::LastProfileWithMap | Choice::LastProfileWithPhone) && active_profile.is_some();
    let code = match choice
    {
        Choice::NoMods => run_vanilla(&configuration, &resolved),
        Choice::NoModsWithMap =>
        {
            open_map_beside(&configuration);
            run_vanilla(&configuration, &resolved)
        }
        Choice::NoModsWithPhone =>
        {
            start_phone(&configuration);
            run_vanilla(&configuration, &resolved)
        }
        Choice::Manager => run_manager(&configuration),
        Choice::LastProfile | Choice::LastProfileWithMap | Choice::LastProfileWithPhone if active_profile.is_none() => run_manager(&configuration),
        Choice::LastProfileWithMap => run_last_profile_with_map(&configuration),
        Choice::LastProfileWithPhone =>
        {
            start_phone(&configuration);
            run_last_profile(&configuration)
        }
        Choice::LastProfile => run_last_profile(&configuration),
    };
    append_log(&format!("exiting with {code}"));
    if !is_noted_by_the_launch
    {
        note_start(&configuration);
    }
    return code;
}

#[cfg(test)]
mod tests;
