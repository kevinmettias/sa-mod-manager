//! `saves get`, `saves patch` and `saves diff`: read, edit and compare a GTA SA save's fields by address.

use crate::prelude::{AppError, BTreeMap, edit_save, enumerate, PathBuf, read_save, resolve};
use super::{usage_error, print_json_report};

pub(super) fn handle_save_get_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut address: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if address.is_none()
                {
                    address = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("saves get takes one file and one address"));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves get needs a save file"))?;
    let address = address.ok_or_else(|| usage_error("saves get needs an address"))?;
    let save = read_save(&path)?;
    let field = resolve(&save, &address)?;
    let value = field.read(&save.bytes).ok_or_else(|| {
        AppError::Usage(format!("address `{address}` has no readable value"))
    })?;
    if json
    {
        print_json_report(&serde_json::json!({
            "address": address,
            "value": value,
        }))?;
        return Ok(());
    }
    println!("{value}");
    return Ok(());
}

pub(super) fn handle_save_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut edits: Vec<(String, String)> = Vec::new();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            "--set" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --set requires address=value"));
                };
                let Some((address, new_value)) = value.split_once('=') else {
                    return Err(usage_error(&format!(
                        "saves patch --set needs address=value, got `{value}`"
                    )));
                };
                edits.push((address.to_string(), new_value.to_string()));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves patch takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves patch needs a save file"))?;
    let report = edit_save(&path, output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

pub(super) fn handle_save_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut left: Option<PathBuf> = None;
    let mut right: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if left.is_none()
                {
                    left = Some(PathBuf::from(other));
                }
                else if right.is_none()
                {
                    right = Some(PathBuf::from(other));
                }
                else
                {
                    return Err(usage_error("saves diff takes two save files"));
                }
            }
        }
    }
    let left = left.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let right = right.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let left_save = read_save(&left)?;
    let right_save = read_save(&right)?;
    let mut values: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for entry in enumerate(&left_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .0 = Some(entry.value);
    }
    for entry in enumerate(&right_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .1 = Some(entry.value);
    }
    let rows: Vec<serde_json::Value> = values
        .into_iter()
        .filter(|(_, (a, b))| a != b)
        .map(|(address, (a, b))| {
            serde_json::json!({
                "address": address,
                "left": a,
                "right": b,
            })
        })
        .collect();
    if json
    {
        print_json_report(&serde_json::json!({ "differences": rows }))?;
        return Ok(());
    }
    if rows.is_empty()
    {
        println!("the two saves match on every named field");
    }
    for row in &rows
    {
        println!(
            "{}: {} -> {}",
            row["address"].as_str().unwrap_or("?"),
            row["left"].as_str().unwrap_or("(absent)"),
            row["right"].as_str().unwrap_or("(absent)")
        );
    }
    return Ok(());
}
