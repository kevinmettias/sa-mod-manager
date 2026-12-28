//! `saves values`: what a player looks for in a save, by the names its package
//! gives them, each with its address for `saves patch`.

use crate::capabilities::save_sheet::{SaveSheet, SheetField, SheetValue, sheet_of_package};
use crate::prelude::{AppError, BTreeMap, PathBuf, PluginSave, SaveCodec, enumerate, fs};
use crate::workspace::resolve_default_save;
use crate::workspace::save_editing::display::display_field;
use crate::workspace::save_editing::route::{SaveCommandRoute, SaveRoute, load_route, resolve_save_command_route, unread_save_error};
use super::{GAME_FLAG, default_game_root_path, game_flag_value, print_json_report, usage_error};

pub(super) fn handle_save_values_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
            _ if path.is_some() => return Err(usage_error("saves values takes one save file")),
            _ => path = Some(PathBuf::from(argument)),
        }
    }
    let (path, bytes, place) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path).map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            let place = path.display().to_string();
            (path, bytes, place)
        }
        None =>
        {
            let root = game.unwrap_or_else(default_game_root_path);
            let save = resolve_default_save(&root)?
                .ok_or_else(|| return AppError::Usage("no save of the active profile was found; name the save file to read".to_string()))?;
            game = Some(root);
            // A save set keeps its saves apart from the game's folder.
            let place = save.place();
            (save.path, save.bytes, place)
        }
    };
    let (route, held) = match resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        SaveCommandRoute::Interpreter(route) =>
        {
            let held = held_by_layout(&route, &bytes)?;
            (route, held)
        }
        SaveCommandRoute::PackageReader =>
        {
            let route = load_route(&path, &bytes, game.as_deref())?.ok_or_else(|| return unread_save_error(&path, bytes.len()))?;
            let listed = PluginSave::parse(SaveCodec::for_save(&path, game.as_deref())?, bytes.clone()).and_then(|save| return enumerate(&save));
            let held: BTreeMap<String, String> = match listed
            {
                Ok(listed) => listed.into_iter().map(|entry| return (entry.address, entry.value)).collect(),
                // As in the window: what the layout describes can be read still.
                Err(error) =>
                {
                    eprintln!("some values are missing, because the reader of this game cannot list the save: {error}");
                    held_by_layout(&route, &bytes)?
                }
            };
            (route, held)
        }
    };
    // Asked of the layout in both cases: only it knows the checksum of every game.
    let place = route.interpret(&bytes)?.place_in_words(place);
    let package = route.package.id;
    let sheet = sheet_of_package(&package)?
        .ok_or_else(|| return AppError::Usage(format!("the package `{package}` names no values; `saves layout` lists every field")))?
        .of_save(|address| return held.contains_key(address));
    if json
    {
        return print_json_report(&json_of(&package, &place, &sheet, &held));
    }
    println!("save: {place}");
    print_values(&sheet, &held);
    return Ok(());
}

fn held_by_layout(route: &SaveRoute, bytes: &[u8]) -> Result<BTreeMap<String, String>, AppError>
{
    let fields = route.interpret(bytes)?.fields;
    let open = fields.iter().filter(|field| return field.closed_by.is_none());
    return Ok(open.map(|field| return (field.path.clone(), display_field(field))).collect());
}

fn print_values(sheet: &SaveSheet, held: &BTreeMap<String, String>)
{
    let mut group = String::new();
    for value in sheet.told(|address| return held.get(address).map(String::as_str))
    {
        if group != value.group
        {
            println!("\n{}", value.group);
            group = value.group;
        }
        println!("  {:<34} {:<26} {}", value.name, value.told, value.address);
    }
}

fn title_of<'v>(value: &'v SheetValue, held: &'v BTreeMap<String, String>) -> &'v str
{
    return value.title(|address| return held.get(address).map(String::as_str));
}

/// What a field holds, and what that is called.
fn shown(field: &SheetField, held: &BTreeMap<String, String>) -> [Option<String>; 2]
{
    let value = held.get(&field.address);
    return [value.cloned(), value.and_then(|value| return field.called(value))];
}

fn json_of(package: &str, path: &str, sheet: &SaveSheet, held: &BTreeMap<String, String>) -> serde_json::Value
{
    let field_json = |column: Option<&String>, field: &SheetField| {
        let [value, called] = shown(field, held);
        return serde_json::json!({
            "column": column,
            "address": field.address,
            "also": field.also,
            "value": value,
            "called": called,
            "limits": field.limits,
            "names": field.names.as_ref().map(|names| return names.iter().collect::<Vec<_>>()),
        });
    };
    let groups: Vec<serde_json::Value> = sheet
        .groups
        .iter()
        .map(|group| {
            let values: Vec<serde_json::Value> = group
                .values
                .iter()
                .map(|value| {
                    let fields = value.fields.iter().enumerate();
                    let fields: Vec<serde_json::Value> =
                        fields.filter_map(|(place, field)| return Some(field_json(group.columns.get(place), field.as_ref()?))).collect();
                    return serde_json::json!({ "name": title_of(value, held), "unit": value.unit, "note": value.note, "fields": fields });
                })
                .collect();
            return serde_json::json!({ "name": group.name, "note": group.note, "values": values });
        })
        .collect();
    return serde_json::json!({ "package": package, "save": path, "groups": groups });
}
