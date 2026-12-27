//! Names that were published under one game's loader or tool and are neutral now.
//!
//! A package, a settings file, a script or a stored profile written before the change still says
//! them, so every place that reads one asks here first. This is the one file of the program that
//! may spell such a name; new code uses the current one and never adds to these lists.

use crate::prelude::*;
use std::borrow::Cow;

/// A field a package file had under another name: the file, the table that holds it, the name it
/// was published under and the one it has now.
const PACKAGE_FIELDS: [(&str, &str, &str, &str); 8] = [
    ("compatibility.toml", "content", "modloader_overlay_folders", "loader_overlay_folders"),
    ("infrastructure.toml", "runtime", "asi", "library"),
    ("game.toml", "ui", "openiv_scaffold", "tool_package_export"),
    ("game.toml", "ui", "openiv_target", "tool_package_target"),
    ("game.toml", "ui", "openiv_game_name", "tool_package_game_name"),
    ("game.toml", "ui", "openiv_archive", "tool_package_archive"),
    ("game.toml", "ui", "openiv_extensions", "tool_package_extensions"),
    ("game.toml", "ui", "openiv_archive_extensions", "tool_package_archive_extensions"),
];

/// An id a package file chose under another name: the file, the table, the field, and the id then
/// and now.
const PACKAGE_IDS: [(&str, &str, &str, &str, &str); 2] = [
    ("conflicts.toml", "conflicts", "strategy", "modloader-virtual", "resource-identity"),
    ("adopt.toml", "adopt", "style", "modloader", "loader-tree"),
];

/// A field of a request to a package's module, now and as modules were first told it. A module
/// built for the first name still finds it.
const REQUEST_FIELDS: [(&str, &str); 2] = [("keep_loader_config", "keep_modloader_ini"), ("library_names", "asi_names")];

/// A field of the documents `conflicts --json` and `explain --json` print, now and as it was first
/// printed. A script that reads the first name still finds it.
const REPORT_FIELDS: [(&str, &str); 4] = [
    ("loader_conflicts", "modloader_conflicts"),
    ("loader_ignored", "modloader_ignored"),
    ("loader_mod_folder", "modloader_folder"),
    ("loader_priority", "modloader_priority"),
];

/// The destination each content route was, before a game could say in `[routes]` where a kind of
/// content goes: shared rules then asked every game for these ids.
const FIRST_DESTINATIONS: [(&str, &str); 8] = [
    ("mod-content", "modloader"),
    ("script", "cleo"),
    ("script-plugin", "cleo_plugins"),
    ("script-module", "cleo_modules"),
    ("script-save", "cleo_saves"),
    ("script-text", "cleo_text"),
    ("plugin", "asi"),
    ("hook-script", "scripts"),
];

const SETTINGS_FIELDS: [(&str, &str); 1] = [("modloader_order_prefix", "loader_order_prefix")];

const COMMANDS: [(&str, &str); 2] = [("modloader", "loader"), ("oiv", "tool-package")];

const FLAGS: [(&str, &str); 1] = [("--no-modloader-profile", "--no-loader-profile")];

/// The folder below the manager's own that holds each profile's folder priorities. It keeps the
/// name it has on every disk: renaming it would leave the priorities behind for a manager of the
/// version before.
pub const STORED_PRIORITY_FOLDER: &str = "modloader_priority";

/// The field of an exported profile bundle that carries those priorities, for the same reason.
pub const BUNDLE_PRIORITY_KEY: &str = "modloader_priority";

/// What starts the part of an environment's fingerprint that covers the priorities. Another text
/// would make every built environment look outdated.
pub const PRIORITY_FINGERPRINT_HEADING: &[u8] = b"\nmodloader-priority\n";

/// Give the fields and ids of the package file at `path` the names they have now. The current name
/// stands when a file has both.
pub(crate) fn update_package_file(path: &Path, root: &mut toml::Table)
{
    let file = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    for (_, table, before, now) in PACKAGE_FIELDS.iter().filter(|(name, ..)| return *name == file)
    {
        for entry in tables_named(root, table)
        {
            rename_field(entry, before, now);
        }
    }
    for (_, table, field, before, now) in PACKAGE_IDS.iter().filter(|(name, ..)| return *name == file)
    {
        for entry in tables_named(root, table)
        {
            if entry.get(*field).and_then(toml::Value::as_str) == Some(*before)
            {
                entry.insert((*field).to_string(), toml::Value::String((*now).to_string()));
            }
        }
    }
}

/// The same for the user's settings file.
pub fn update_settings(settings: &mut serde_json::Value)
{
    let Some(fields) = settings.as_object_mut() else
    {
        return;
    };
    for (before, now) in SETTINGS_FIELDS
    {
        if let Some(value) = fields.remove(before)
        {
            fields.entry(now).or_insert(value);
        }
    }
}

/// `payload` with each renamed field also under the name it was published with. A request without
/// one, which is nearly every request and may hold a whole save, is not copied.
pub(crate) fn with_first_request_names(payload: &serde_json::Value) -> Cow<'_, serde_json::Value>
{
    if !has_renamed_field(payload)
    {
        return Cow::Borrowed(payload);
    }
    let mut payload = payload.clone();
    add_first_names(&mut payload, &REQUEST_FIELDS);
    return Cow::Owned(payload);
}

/// `report` with each renamed field also under the name it was first printed with.
#[must_use]
pub fn with_first_report_names(mut report: serde_json::Value) -> serde_json::Value
{
    add_first_names(&mut report, &REPORT_FIELDS);
    return report;
}

fn has_renamed_field(payload: &serde_json::Value) -> bool
{
    return match payload
    {
        serde_json::Value::Object(fields) => fields.iter().any(|(name, value)| {
            return REQUEST_FIELDS.iter().any(|(now, _)| return name == now) || has_renamed_field(value);
        }),
        serde_json::Value::Array(values) => values.iter().any(has_renamed_field),
        _ => false,
    };
}

fn add_first_names(document: &mut serde_json::Value, names: &[(&str, &str)])
{
    match document
    {
        serde_json::Value::Object(fields) =>
        {
            for (now, before) in names
            {
                if let Some(value) = fields.get(*now).cloned()
                {
                    fields.entry(*before).or_insert(value);
                }
            }
            for value in fields.values_mut()
            {
                add_first_names(value, names);
            }
        }
        serde_json::Value::Array(values) => values.iter_mut().for_each(|value| add_first_names(value, names)),
        _ => {}
    }
}

/// The destination id a package without `[routes]` gives the content of `route`.
pub(crate) fn first_destination_of_route(route: &str) -> Option<&'static str>
{
    return FIRST_DESTINATIONS.iter().find(|(name, _)| return *name == route).map(|(_, destination)| return *destination);
}

/// The arguments of a command line with every command and flag under its current name.
pub fn current_arguments(mut arguments: Vec<String>) -> Vec<String>
{
    let asks_for_help = arguments.first().is_some_and(|first| return first == "help");
    if let Some(command) = arguments.get_mut(usize::from(asks_for_help))
        && let Some((_, now)) = COMMANDS.iter().find(|(before, _)| return command == before)
    {
        *command = (*now).to_string();
    }
    for argument in &mut arguments
    {
        if let Some((_, now)) = FLAGS.iter().find(|(before, _)| return argument == before)
        {
            *argument = (*now).to_string();
        }
    }
    return arguments;
}

/// Every table a file has under `name`: one `[name]`, or each `[[name]]`.
fn tables_named<'a>(root: &'a mut toml::Table, name: &str) -> Vec<&'a mut toml::Table>
{
    return match root.get_mut(name)
    {
        Some(toml::Value::Table(table)) => vec![table],
        Some(toml::Value::Array(entries)) => entries.iter_mut().filter_map(toml::Value::as_table_mut).collect(),
        _ => Vec::new(),
    };
}

fn rename_field(table: &mut toml::Table, before: &str, now: &str)
{
    if let Some(value) = table.remove(before)
        && !table.contains_key(now)
    {
        table.insert(now.to_string(), value);
    }
}

#[cfg(test)]
mod tests;
