//! `saves get`, `saves patch` and `saves diff`: read, edit and compare a GTA SA save's fields by address.

use crate::prelude::{AppError, BTreeMap, Serialize, SaveCodec, edit_save, enumerate, fs, PathBuf, read_save, read_save_with, resolve};
use super::layout::{SaveCommandRoute, display_field, resolve_save_command_route};
use super::layout_edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};
use super::{default_game_root_path, GAME_FLAG, game_flag_value, usage_error, print_json_report};
use crate::prelude::Path;
use crate::workspace::save_write::OpenedSave;
use crate::workspace::{DefaultSaveOrigin, SetSave, resolve_default_save};

pub(super) fn handle_save_get_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut address: Option<String> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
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
    let bytes = fs::read(&path)
        .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    match resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        SaveCommandRoute::Interpreter(route) =>
        {
            let annotated = route.interpret(&bytes)?;
            let Some(field) = annotated.fields.iter().find(|field| field.path == address) else
            {
                return Err(AppError::Usage(format!("unknown save field `{address}`")));
            };
            if json
            {
                print_json_report(&serde_json::json!({
                    "address": address,
                    "value": field.value,
                    "type": field.kind.name(),
                    "unit": field.unit,
                }))?;
                return Ok(());
            }
            println!("{}", display_field(field));
            return Ok(());
        }
        SaveCommandRoute::PackageReader =>
        {}
    }
    let save = read_save(&path, game.as_deref())?;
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
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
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
    if edits.is_empty()
    {
        return Err(usage_error("saves patch needs --set address=value"));
    }
    let (path, bytes, in_set) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes, None)
        }
        None => save_to_play_on(&default_game_root_path())?,
    };
    let opened = OpenedSave { path: &path, bytes: &bytes, in_set: in_set.as_ref() };
    match resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        SaveCommandRoute::Interpreter(route) =>
        {
            let request = LayoutPatchRequest {
                opened,
                route: &route,
                edits: &edits,
                marks: &[],
                options: LayoutPatchOptions { output, backup_dir },
            };
            let report = edit_layout_save(&request)?;
            return print_patch_summary(&summarize_layout_report(report), json);
        }
        SaveCommandRoute::PackageReader =>
        {}
    }
    let codec = SaveCodec::for_save(&path, game.as_deref())?;
    let report = edit_save(&codec, opened, output.as_deref(), backup_dir.as_deref(), &edits)?;
    let summary = PatchSummary {
        source: report.source,
        source_sha256: report.source_sha256,
        output: report.output,
        output_sha256: report.output_sha256,
        backup: report.backup,
        backup_sha256: report.backup_sha256,
        checksum_ok: report.checksum_ok,
        changes: report
            .changes
            .into_iter()
            .map(|change| PatchChange {
                address: change.address,
                old: change.old,
                new: change.new,
            })
            .collect(),
        notes: report.notes,
    };
    return print_patch_summary(&summary, json);
}

/// The save the active profile goes on from, and the save set it is in. While
/// the game runs that save is the game's, so it is not edited then.
pub(super) fn save_to_play_on(game_root: &Path) -> Result<(PathBuf, Vec<u8>, Option<SetSave>), AppError>
{
    let save = resolve_default_save(game_root)?.ok_or_else(|| {
        return usage_error("no save of the active profile was found; name the save file to edit");
    })?;
    return match save.origin
    {
        DefaultSaveOrigin::Vault(stored) => Ok((save.path, save.bytes, Some(stored))),
        DefaultSaveOrigin::LiveRoot => Ok((save.path, save.bytes, None)),
        DefaultSaveOrigin::LiveSession { .. } => Err(AppError::Usage(format!(
            "a session is running on {}; end it before editing its save",
            save.path.display()
        ))),
    };
}

pub(super) fn summarize_layout_report(report: super::layout_edit::LayoutEditReport) -> PatchSummary
{
    return PatchSummary {
        source: report.source,
        source_sha256: report.source_sha256,
        output: report.output,
        output_sha256: report.output_sha256,
        backup: report.backup,
        backup_sha256: report.backup_sha256,
        checksum_ok: report.checksum_ok,
        changes: report
            .changes
            .into_iter()
            .map(|change| PatchChange {
                address: change.address,
                old: change.old,
                new: change.new,
            })
            .collect(),
        notes: report.notes,
    };
}

#[derive(Serialize)]
struct PatchChange
{
    address: String,
    old: String,
    new: String,
}

#[derive(Serialize)]
pub(super) struct PatchSummary
{
    source: String,
    source_sha256: String,
    output: String,
    output_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup_sha256: Option<String>,
    checksum_ok: bool,
    changes: Vec<PatchChange>,
    notes: Vec<String>,
}

pub(super) fn print_patch_summary(summary: &PatchSummary, json: bool) -> Result<(), AppError>
{
    if json
    {
        print_json_report(summary)?;
        return Ok(());
    }
    println!("source: {} ({})", summary.source, summary.source_sha256);
    println!("output: {} ({})", summary.output, summary.output_sha256);
    if let Some(backup) = &summary.backup
    {
        println!("backup: {backup}");
    }
    for change in &summary.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    for note in &summary.notes
    {
        println!("note: {note}");
    }
    println!("checksum: {}", if summary.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

pub(super) fn handle_save_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut left: Option<PathBuf> = None;
    let mut right: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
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
    let codec = SaveCodec::for_both_saves(&left, &right, game.as_deref())?;
    let left_save = read_save_with(codec.clone(), &left)?;
    let right_save = read_save_with(codec, &right)?;
    let mut values: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for entry in enumerate(&left_save)?
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .0 = Some(entry.value);
    }
    for entry in enumerate(&right_save)?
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
