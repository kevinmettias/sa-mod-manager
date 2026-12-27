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
            other if other.starts_with('-') => return Err(AppError::Usage(format!("unexpected argument `{other}`"))),
            _ if path.is_some() => return Err(usage_error("saves values takes one save file")),
            _ => path = Some(PathBuf::from(argument)),
        }
    }
    let (path, bytes) = match path
    {
        Some(path) =>
        {
            let bytes = fs::read(&path).map_err(|err| AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            (path, bytes)
        }
        None =>
        {
            let root = game.unwrap_or_else(default_game_root_path);
            let save = resolve_default_save(&root)?
                .ok_or_else(|| return usage_error("no save of the active profile was found; name the save file to read"))?;
            game = Some(root);
            (save.path, save.bytes)
        }
    };
    let (package, held) = match resolve_save_command_route(&path, &bytes, game.as_deref())?
    {
        SaveCommandRoute::Interpreter(route) =>
        {
            let held = held_by_layout(&route, &bytes)?;
            (route.package.id, held)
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
            (route.package.id, held)
        }
    };
    let sheet = sheet_of_package(&package)?
        .ok_or_else(|| return AppError::Usage(format!("the package `{package}` names no values; `saves layout` lists every field")))?
        .of_save(|address| return held.contains_key(address));
    if json
    {
        return print_json_report(&json_of(&package, &path.display().to_string(), &sheet, &held));
    }
    println!("save: {}", path.display());
    print_values(&sheet, &held);
    return Ok(());
}

fn held_by_layout(route: &SaveRoute, bytes: &[u8]) -> Result<BTreeMap<String, String>, AppError>
{
    let fields = route.interpret(bytes)?.fields;
    return Ok(fields.iter().map(|field| return (field.path.clone(), display_field(field))).collect());
}

fn print_values(sheet: &SaveSheet, held: &BTreeMap<String, String>)
{
    for group in &sheet.groups
    {
        println!("\n{}", group.name);
        for value in &group.values
        {
            for (place, field) in value.fields.iter().enumerate()
            {
                let Some(field) = field else
                {
                    continue;
                };
                let title = title_of(value, held);
                let name = group.columns.get(place).map_or_else(|| return title.to_string(), |column| return format!("{title}, {column}"));
                let [number, called] = shown(field, held);
                let told = called.unwrap_or_else(|| return format!("{} {}", number.unwrap_or_default(), value.unit).trim_end().to_string());
                println!("  {name:<34} {told:<26} {}", field.address);
            }
        }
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
