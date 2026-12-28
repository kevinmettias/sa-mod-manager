//! `saves edit`: write an edited copy of a save with its checksum recalculated; the original is never modified.

use super::checked_writing::{WriteChecks, print_findings};
use super::fields::refuse_layout_save;
use super::{AppError, GAME_FLAG, PathBuf, game_flag_value, usage_error, open_save_document, print_json_report};
use crate::capabilities::progress::ChangeFinding;
use crate::prelude::Path;

pub(in crate::cli) fn handle_save_edit_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut edits: Vec<(String, String)> = Vec::new();
    let mut json = false;
    let mut checks = WriteChecks::default();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        if checks.take(&argument, &mut iter)?
        {
            continue;
        }
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--name" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --name requires a value"));
                };
                edits.push(("name".to_string(), value));
            }
            "--money" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --money requires a value"));
                };
                edits.push(("money".to_string(), value));
            }
            "--set" => {
                let assignment = iter.next().unwrap_or_default();
                let Some((field, value)) = assignment.split_once('=') else {
                    return Err(usage_error("saves edit --set requires FIELD=VALUE"));
                };
                edits.push((field.trim().to_string(), value.to_string()));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves edit takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves edit needs a save file"))?;
    if output.is_none() && !checks.is_dry_run
    {
        return Err(usage_error("saves edit needs --output <new-file>; the original save is never modified"));
    }
    if edits.is_empty()
    {
        return Err(usage_error("saves edit needs at least one --set FIELD=VALUE"));
    }
    refuse_layout_save("edit", &path, game.as_deref())?;
    let mut document = open_save_document(&path, game.as_deref())?;
    for (field, text) in &edits
    {
        let value = document.typed_value(field, text);
        document.set(field, value)?;
    }
    let findings = document.findings()?;
    let Some(output) = output.filter(|_| return !checks.is_dry_run) else
    {
        return look_at(&path, &document.changes(), &findings, json);
    };
    checks.require(&findings)?;
    let report = document.write_derived(&output, &checks.consent())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("derived: {} ({})", report.output, report.output_sha256);
    for change in &report.changes
    {
        println!("  {change}");
    }
    print_findings(&report.findings);
    return Ok(());
}

/// Tell what the command would do.
fn look_at(save: &Path, changes: &[String], findings: &[ChangeFinding], json: bool) -> Result<(), AppError>
{
    if json
    {
        return print_json_report(&serde_json::json!({ "dry_run": true, "source": save, "changes": changes, "findings": findings }));
    }
    println!("dry run, nothing is written: {}", save.display());
    for change in changes
    {
        println!("  {change}");
    }
    print_findings(findings);
    return Ok(());
}
