//! `saves get`, `saves patch` and `saves diff`: read, edit and compare the fields of saves by address.

use crate::prelude::{AppError, BTreeMap, Serialize, SaveCodec, edit_save, enumerate, fs, PathBuf, read_save, read_save_with, resolve};
use crate::workspace::save_editing::route::{SaveCommandRoute, resolve_save_command_route};
use crate::workspace::save_editing::display::display_field;
use crate::workspace::save_editing::edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};
use super::presets::{edits_of_builtin_presets, edits_of_presets};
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

/// What to change in a save, and where the result goes.
#[derive(Default)]
pub(super) struct PatchWanted
{
    /// Without one, the save the active profile goes on from.
    pub(super) path: Option<PathBuf>,
    pub(super) game: Option<PathBuf>,
    pub(super) output: Option<PathBuf>,
    pub(super) backup_dir: Option<PathBuf>,
    pub(super) presets: Vec<String>,
    /// Fields to set after the presets, so that these win.
    pub(super) edits: Vec<(String, String)>,
}

pub(super) fn handle_save_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut wanted = PatchWanted::default();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => wanted.game = Some(game_flag_value(iter.next())?),
            "--preset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --preset requires the name of a preset"));
                };
                wanted.presets.push(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --output requires a path"));
                };
                wanted.output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --backup-dir requires a path"));
                };
                wanted.backup_dir = Some(PathBuf::from(value));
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
                wanted.edits.push((address.to_string(), new_value.to_string()));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if wanted.path.is_some()
                {
                    return Err(usage_error("saves patch takes one save file"));
                }
                wanted.path = Some(PathBuf::from(other));
            }
        }
    }
    if wanted.edits.is_empty() && wanted.presets.is_empty()
    {
        return Err(usage_error("saves patch needs --set address=value or --preset name"));
    }
    return print_patch_summary(&patch_save(wanted)?, json);
}

/// Change a save as `wanted` says.
pub(super) fn patch_save(wanted: PatchWanted) -> Result<PatchSummary, AppError>
{
    let PatchWanted { path, game, output, backup_dir, presets, edits } = wanted;
    let (path, bytes, in_set) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path)
                .map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes, None)
        }
        None => save_to_play_on(&game.clone().unwrap_or_else(default_game_root_path))?,
    };
    let opened = OpenedSave { path: &path, bytes: &bytes, in_set: in_set.as_ref() };
    match resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        SaveCommandRoute::Interpreter(route) =>
        {
            let of_presets = match presets.as_slice()
            {
                [] => Vec::new(),
                names => edits_of_presets(&route, &route.interpret(&bytes)?, names)?,
            };
            let edits = last_of_each(of_presets, edits)?;
            let request = LayoutPatchRequest {
                opened,
                route: &route,
                edits: &edits,
                marks: &[],
                options: LayoutPatchOptions { output, backup_dir },
            };
            let report = edit_layout_save(&request)?;
            return Ok(summarize_layout_report(report));
        }
        SaveCommandRoute::PackageReader =>
        {}
    }
    let codec = SaveCodec::for_save(&path, game.as_deref())?;
    let edits = last_of_each(edits_of_builtin_presets(&codec, &bytes, &presets)?, edits)?;
    let report = edit_save(&codec, opened, output.as_deref(), backup_dir.as_deref(), &edits)?;
    return Ok(PatchSummary {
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
    });
}

/// The edits of the presets and then the others, with one value for each
/// address: the last.
fn last_of_each(
    of_presets: Vec<(String, String)>,
    others: Vec<(String, String)>,
) -> Result<Vec<(String, String)>, AppError>
{
    let mut edits: Vec<(String, String)> = Vec::new();
    for (address, value) in of_presets.into_iter().chain(others)
    {
        match edits.iter_mut().find(|(known, _)| return *known == address)
        {
            Some((_, known)) => *known = value,
            None => edits.push((address, value)),
        }
    }
    if edits.is_empty()
    {
        return Err(AppError::Usage("the save holds all of it already; nothing was written".to_string()));
    }
    return Ok(edits);
}

/// `copy` and `edit` ask the codec of a game for more than single fields. A
/// game whose package describes its saves field by field has none.
pub(super) fn refuse_layout_save(command: &str, path: &Path, game: Option<&Path>) -> Result<(), AppError>
{
    let bytes = fs::read(path).map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    return match resolve_save_command_route(path, &bytes, game)?
    {
        SaveCommandRoute::PackageReader => Ok(()),
        SaveCommandRoute::Interpreter(route) => Err(AppError::Usage(format!(
            "`saves {command}` cannot change the saves of package `{}`; change single fields with `saves patch` and checklist items with `saves mark`",
            route.package.id
        ))),
    };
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
        DefaultSaveOrigin::LiveSession { .. } => Err(crate::workspace::save_editing::running_session::running_session_error(&save.path)),
    };
}

pub(super) fn summarize_layout_report(report: crate::workspace::save_editing::edit::LayoutEditReport) -> PatchSummary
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

/// The named values of two saves, by address; `None` where a save has no such
/// field.
type ValuesOfBoth = BTreeMap<String, (Option<String>, Option<String>)>;

/// What to say of two saves that no one layout describes.
pub(super) fn not_comparable(left: &Path, right: &Path) -> AppError
{
    return AppError::Usage(format!(
        "{} and {} are saves of different games or formats, so they have no fields to compare",
        left.display(),
        right.display()
    ));
}

/// Read both saves with the package of their game. Two saves that are not read
/// alike have no fields to compare.
fn values_of_both(left: &Path, right: &Path, game: Option<&Path>) -> Result<ValuesOfBoth, AppError>
{
    let read = |path: &Path| -> Result<(SaveCommandRoute, Vec<u8>), AppError> {
        let bytes = fs::read(path)
            .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
        return Ok((resolve_save_command_route(path, &bytes, game)?, bytes));
    };
    let (left_values, right_values) = match (read(left)?, read(right)?)
    {
        ((SaveCommandRoute::Interpreter(route), bytes), (SaveCommandRoute::Interpreter(other), other_bytes))
            if route.package.id == other.package.id && route.save_format_id() == other.save_format_id() =>
        {
            (route.named_values(&bytes)?, other.named_values(&other_bytes)?)
        }
        ((SaveCommandRoute::PackageReader, _), (SaveCommandRoute::PackageReader, _)) =>
        {
            let codec = SaveCodec::for_both_saves(left, right, game)?;
            let listed = |path: &Path, codec: SaveCodec| -> Result<Vec<(String, String)>, AppError> {
                let entries = enumerate(&read_save_with(codec, path)?)?;
                return Ok(entries.into_iter().map(|entry| return (entry.address, entry.value)).collect());
            };
            (listed(left, codec.clone())?, listed(right, codec)?)
        }
        _ => return Err(not_comparable(left, right)),
    };
    let mut values = ValuesOfBoth::new();
    for (address, value) in left_values
    {
        values.entry(address).or_default().0 = Some(value);
    }
    for (address, value) in right_values
    {
        values.entry(address).or_default().1 = Some(value);
    }
    return Ok(values);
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
    let values = values_of_both(&left, &right, game.as_deref())?;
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
