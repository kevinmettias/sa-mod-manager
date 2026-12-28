//! `saves get`, `saves patch` and `saves diff`: read, edit and compare the fields of saves by address.

use crate::capabilities::save_sheet::{SaveSheet, sheet_of_package};
use crate::capabilities::progress::ChangeFinding;
use crate::prelude::{AppError, BTreeSet, PluginSave, Serialize, SaveCodec, enumerate, fs, PathBuf, read_save, resolve};
use crate::workspace::save_editing::change_plan::ChangeRequest;
use crate::workspace::save_editing::route::{SaveCommandRoute, load_route, resolve_save_command_route};
use crate::workspace::save_editing::display::display_field;
use crate::cli::asked_save::no_save_found;
use super::checked_writing::{Outcome, WriteChecks, WriteTo, change_save, print_findings};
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
                return Err(AppError::CommandLine(format!(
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
    pub(super) checks: WriteChecks,
}

pub(super) fn handle_save_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut wanted = PatchWanted::default();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        if wanted.checks.take(&argument, &mut iter)?
        {
            continue;
        }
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
                return Err(AppError::CommandLine(format!(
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
    return patch_save(wanted)?.print(json);
}

/// Change a save as `wanted` says, or look at the change.
pub(super) fn patch_save(wanted: PatchWanted) -> Result<Outcome, AppError>
{
    let PatchWanted { path, game, output, backup_dir, presets, edits, checks } = wanted;
    let to = WriteTo { output, backup_dir, game: game.clone().or_else(|| return path.is_none().then(default_game_root_path)) };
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
            let annotated = route.interpret(&bytes)?;
            let held = |address: &str| {
                let field = annotated.fields.iter().find(|field| return field.path == address && field.closed_by.is_none());
                return field.map(display_field);
            };
            let sheet = sheet_of_package(&route.package.id)?.unwrap_or_default().of_save(held);
            let edits = last_of_each(&sheet, str::to_string, of_presets, edits)?;
            return change_save(&ChangeRequest { opened, route: Some(&route), codec: None, edits: &edits, marks: &[] }, &checks, to);
        }
        SaveCommandRoute::PackageReader =>
        {}
    }
    let codec = SaveCodec::for_save(&path, game.as_deref())?;
    let save = PluginSave::parse(codec.clone(), bytes.clone())?;
    // Once listed, the fields are found without asking the reader for each.
    let _ = enumerate(&save)?;
    // The reader knows more than one name for a field: its place tells which it is.
    let place = |address: &str| {
        return resolve(&save, address).map_or_else(|_| return address.to_string(), |field| return format!("{:?} at {:#x}", field.kind, field.offset));
    };
    let route = load_route(&path, &bytes, game.as_deref())?;
    let sheet = match &route
    {
        Some(route) => sheet_of_package(&route.package.id)?.unwrap_or_default(),
        None => SaveSheet::default(),
    };
    let edits = last_of_each(&sheet, place, edits_of_builtin_presets(&codec, &bytes, &presets)?, edits)?;
    return change_save(&ChangeRequest { opened, route: route.as_ref(), codec: Some(&codec), edits: &edits, marks: &[] }, &checks, to);
}

/// The edits of the presets and then the others, with one value for each field:
/// the last. `field` tells which one an address names. What the game keeps twice
/// is written twice, unless the same edits give the second field its own value.
fn last_of_each(
    sheet: &SaveSheet,
    field: impl Fn(&str) -> String,
    of_presets: Vec<(String, String)>,
    others: Vec<(String, String)>,
) -> Result<Vec<(String, String)>, AppError>
{
    let mut fields: Vec<String> = Vec::new();
    let mut edits: Vec<(String, String)> = Vec::new();
    for given in [of_presets, others]
    {
        let named: BTreeSet<String> = given.iter().map(|(address, _)| return field(address)).collect();
        let mut along = Vec::new();
        for (address, value) in &given
        {
            let place = field(address);
            let same = sheet.along(|known| return known == address || field(known) == place);
            along.extend(same.filter(|other| return !named.contains(&field(other))).map(|other| return (other.to_string(), value.clone())));
        }
        for (address, value) in given.into_iter().chain(along)
        {
            let place = field(&address);
            match fields.iter().position(|known| return *known == place).and_then(|index| return edits.get_mut(index))
            {
                Some((_, known)) => *known = value,
                None =>
                {
                    fields.push(place);
                    edits.push((address, value));
                }
            }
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
    return refuse_layout(path, game, |package| {
        return format!(
            "`saves {command}` cannot change the saves of package `{package}`; change single fields with `saves patch` and checklist items with `saves mark`"
        );
    });
}

/// The same for `dump`, which lists the blocks that only such a codec knows.
pub(super) fn refuse_layout_dump(path: &Path, game: Option<&Path>) -> Result<(), AppError>
{
    return refuse_layout(path, game, |package| {
        return format!(
            "package `{package}` describes its saves field by field, so there are no blocks to dump; `saves layout` prints every field, and \
             `saves values` what a player looks for"
        );
    });
}

fn refuse_layout(path: &Path, game: Option<&Path>, told: impl FnOnce(&str) -> String) -> Result<(), AppError>
{
    let bytes = fs::read(path).map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    return match resolve_save_command_route(path, &bytes, game)?
    {
        SaveCommandRoute::PackageReader => Ok(()),
        SaveCommandRoute::Interpreter(route) => Err(AppError::Usage(told(&route.package.id))),
    };
}

/// The save the active profile goes on from, and the save set it is in. While
/// the game runs that save is the game's, so it is not edited then.
pub(super) fn save_to_play_on(game_root: &Path) -> Result<(PathBuf, Vec<u8>, Option<SetSave>), AppError>
{
    // A play that was cut off holds its saves as a running one does, until it is ended.
    crate::workspace::finish_cut_off_play(game_root)?;
    let save = resolve_default_save(game_root)?.ok_or_else(|| return no_save_found(game_root))?;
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
        findings: report.findings,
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
    /// What stood against the change, and was agreed to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    findings: Vec<ChangeFinding>,
    pub(super) notes: Vec<String>,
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
    print_findings(&summary.findings);
    for note in &summary.notes
    {
        println!("note: {note}");
    }
    println!("checksum: {}", if summary.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn edits(given: &[(&str, &str)]) -> Vec<(String, String)>
    {
        return given.iter().map(|(address, value)| return ((*address).to_string(), (*value).to_string())).collect();
    }

    #[test]
    fn what_the_game_keeps_twice_is_written_twice_and_the_last_value_counts()
    {
        let sheet = sheet_of_package("gta-sa").expect("the package is read").expect("it names values");
        let written = |presets: &[(&str, &str)], others: &[(&str, &str)]| {
            // The reader takes both spellings for the same field.
            let field = |address: &str| return address.replace('[', ".").replace(']', "");
            return last_of_each(&sheet, field, edits(presets), edits(others)).expect("there is something to write");
        };
        let (money, screen) = ("player_info.money", "player_info.money_on_screen");
        assert_eq!(written(&[], &[(money, "5")]), edits(&[(money, "5"), (screen, "5")]));
        assert_eq!(written(&[(money, "9")], &[(money, "5")]), edits(&[(money, "5"), (screen, "5")]), "an edit counts over a preset");
        assert_eq!(written(&[], &[(money, "5"), (screen, "7")]), edits(&[(money, "5"), (screen, "7")]), "its own value stays");
        assert_eq!(written(&[], &[("tags.0", "0"), ("tags[0]", "255")]), edits(&[("tags.0", "255")]));
        assert!(last_of_each(&sheet, str::to_string, Vec::new(), Vec::new()).is_err());
    }
}
