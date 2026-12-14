//! `option`: select or clear one of an imported package's option groups.

use crate::prelude::{AppError, OptionSelectionReport, ProfileModActivation, set_mod_option};
use super::{CliArguments, parse_on_off, game_root_from_cli_arguments};

pub(super) fn handle_option_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let option = cursor.required("option")?;
    let state = cursor.required("on or off")?;
    let enabled = parse_on_off(&state)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let report: OptionSelectionReport = set_mod_option(
        &game_root,
        &mod_id,
        &option,
        if enabled
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    )?;
    let state = if report.enabled { "selected" } else { "cleared" };
    let selected = if report.included_options.is_empty()
    {
        String::new()
    }
    else
    {
        format!("; selected: {}", report.included_options.join(", "))
    };
    println!(
        "{} option `{}` {state} ({} install root(s)){selected}",
        report.mod_id, report.option, report.install_root_count
    );
    return Ok(());
}
