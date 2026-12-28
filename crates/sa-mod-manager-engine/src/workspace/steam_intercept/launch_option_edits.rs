//! Byte edits that set, insert or remove one app's `LaunchOptions` value, and applying them to the text.

use super::{AppError, locate_launch_option};
use sa_mod_manager_steam::vdf_tokens::offset_past;

/// Return the byte edit that sets one app's LaunchOptions value.
pub(super) fn launch_option_edit(
    text: &str,
    app_id: &str,
    value: &str,
) -> Result<(usize, usize, String), AppError>
{
    let location = locate_launch_option(text, app_id)?;
    if let Some((start, end)) = location.value
    {
        return Ok((start, end, quote_vdf(value)));
    }
    if let Some(open) = location.app_open
    {
        let indent = line_indent(text, open);
        let insertion = format!("\n{indent}\t\"LaunchOptions\"\t\t{}", quote_vdf(value));
        let after_open = offset_past(open, 1)?;
        return Ok((after_open, after_open, insertion));
    }
    if let Some(close) = location.apps_close
    {
        let indent = line_indent(text, close);
        let insertion = format!(
            "\n{indent}\t\"{app_id}\"\n{indent}\t{{\n{indent}\t\t\"LaunchOptions\"\t\t{}\n{indent}\t}}",
            quote_vdf(value)
        );
        return Ok((close, close, insertion));
    }
    return Err(AppError::Usage(format!(
        "Steam config has no apps section for app {app_id}; launch the game once so Steam \
         creates it"
    )));
}

pub(super) fn quote_vdf(value: &str) -> String
{
    let mut quoted = String::from("\"");
    for character in value.chars()
    {
        match character
        {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    return quoted;
}

pub(super) fn line_indent(text: &str, offset: usize) -> String
{
    let before = text.get(..offset).unwrap_or_default();
    let line = before.rsplit_once('\n').map_or(before, |(_, line)| line);
    return line
        .chars()
        .take_while(|character| *character == '\t' || *character == ' ')
        .collect();
}

/// Remove the whole `LaunchOptions` property line when the key did not exist
/// before installation.
pub(super) fn launch_option_removal_edit(
    text: &str,
    app_id: &str,
) -> Result<Option<(usize, usize, String)>, AppError>
{
    let location = locate_launch_option(text, app_id)?;
    let Some(property_start) = location.property_start else {
        return Ok(None);
    };
    let (before, from_property) = text.split_at_checked(property_start).ok_or_else(|| {
        AppError::Usage("LaunchOptions lies outside the Steam config text".to_string())
    })?;
    let line_start = match before.rfind('\n')
    {
        Some(newline) => offset_past(newline, 1)?,
        None => 0,
    };
    let line_end = match from_property.find('\n')
    {
        Some(newline) =>
        {
            let at_newline = offset_past(property_start, newline)?;
            offset_past(at_newline, 1)?
        }
        None => text.len(),
    };
    return Ok(Some((line_start, line_end, String::new())));
}

pub(super) fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> String
{
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.0));
    let mut updated = text.to_string();
    for (start, end, replacement) in edits
    {
        updated.replace_range(start..end, &replacement);
    }
    return updated;
}
