//! `saves preset`: list the edits a game offers by name, or apply one to a save.

use crate::capabilities::package_store::{PackageOutcome, platform_packages};
use crate::capabilities::save_layout::{FittedPreset, PresetChange, PresetText, UNPROVEN, parse_save_layout};
use crate::capabilities::AnnotatedLayout;
use crate::prelude::{AppError, Path, PathBuf, PluginSave, SaveCodec, Serialize, enumerate, fit_codec_preset, fs, preset_edits};
use crate::workspace::PresetInfo;
use super::fields::{PatchWanted, patch_save};
use crate::workspace::save_editing::route::{SaveCommandRoute, SaveRoute, resolve_save_command_route};
use super::{GAME_FLAG, game_flag_value, usage_error, print_json_report};

/// One preset in a listing.
#[derive(Serialize)]
struct ListedPreset
{
    /// What `--preset` takes.
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<String>,
    /// How many fields of the given save it changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    changes: Option<usize>,
    /// The fields it would write whose meaning is documented, and not verified.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unproven: Vec<String>,
}

impl From<PresetInfo> for ListedPreset
{
    fn from(preset: PresetInfo) -> Self
    {
        return Self { name: preset.name, title: None, description: preset.description, package: None, changes: None, unproven: Vec::new() };
    }
}

impl ListedPreset
{
    fn of_package(text: PresetText, package: &str) -> Self
    {
        return Self {
            name: text.id,
            title: Some(text.name),
            description: text.description,
            package: Some(package.to_string()),
            changes: None,
            unproven: Vec::new(),
        };
    }

    fn line(&self) -> String
    {
        let title = self.title.as_ref().map_or_else(String::new, |title| return format!("{title}. "));
        let changes = match self.changes
        {
            None => String::new(),
            Some(0) => " [the save has all of it]".to_string(),
            Some(1) => " [changes 1 field]".to_string(),
            Some(count) => format!(" [changes {count} fields]"),
        };
        return format!("{:<24} {title}{}{changes}", self.name, self.description);
    }
}

pub(super) fn handle_save_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut positional: Vec<String> = Vec::new();
    let mut wanted = PatchWanted::default();
    let mut list = false;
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
            "--list" => list = true,
            GAME_FLAG => wanted.game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --output requires a path"));
                };
                wanted.output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --backup-dir requires a path"));
                };
                wanted.backup_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') && positional.is_empty() =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.trim_start_matches("--").to_string()),
        }
    }
    if list
    {
        let listed = match positional.as_slice()
        {
            [] => every_preset(wanted.game.as_deref())?,
            [save] => presets_of_save(Path::new(save), wanted.game.as_deref())?,
            _ => return Err(usage_error("saves preset --list takes one save file at most")),
        };
        return print_presets(&listed, json);
    }
    let [path, name] = positional.as_slice() else
    {
        return Err(usage_error(
            "saves preset needs a save file and a preset name (or --list)",
        ));
    };
    wanted.path = Some(PathBuf::from(path));
    wanted.presets = vec![name.clone()];
    let summary = patch_save(wanted)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "preset": name,
            "report": summary,
        }))?;
        return Ok(());
    }
    println!("preset: {name}");
    return summary.print(false);
}

fn print_presets(presets: &[ListedPreset], json: bool) -> Result<(), AppError>
{
    if json
    {
        return print_json_report(&serde_json::json!(presets));
    }
    if presets.is_empty()
    {
        println!("no presets");
    }
    let mut heading: Option<&str> = None;
    for preset in presets
    {
        if let Some(package) = preset.package.as_deref()
            && heading != Some(package)
        {
            println!("package {package}:");
            heading = Some(package);
        }
        println!("{}", preset.line());
        if !preset.unproven.is_empty()
        {
            println!("{:<24} {UNPROVEN}: {}", "", preset.unproven.join(", "));
        }
    }
    return Ok(());
}

/// The presets that fit one save, and how much each of them would change in it.
fn presets_of_save(path: &Path, game: Option<&Path>) -> Result<Vec<ListedPreset>, AppError>
{
    let bytes = fs::read(path)
        .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
    let SaveCommandRoute::Interpreter(route) = resolve_save_command_route(path, &bytes, game)? else
    {
        return presets_of_codec(&PluginSave::parse(SaveCodec::for_save(path, game)?, bytes)?);
    };
    let fitted = route.presets_for(&route.interpret(&bytes)?)?;
    return Ok(fitted
        .into_iter()
        .map(|preset| {
            let changes = preset.changes(|_| return None);
            return ListedPreset {
                changes: Some(changes.len()),
                unproven: changes.iter().filter(|change| return change.is_unproven).map(|change| return change.address.to_string()).collect(),
                ..ListedPreset::of_package(preset.text.clone(), &route.package.id)
            };
        })
        .collect());
}

/// The presets that the game's own save codec brings, for one save.
fn presets_of_codec(save: &PluginSave) -> Result<Vec<ListedPreset>, AppError>
{
    // Once listed, the fields are found without asking the codec for each.
    let _ = enumerate(save)?;
    let mut listed = Vec::new();
    for preset in save.codec.presets()?
    {
        let text = PresetText { id: preset.name.clone(), name: preset.name.clone(), description: preset.description.clone() };
        match fit_codec_preset(save, save, text)
        {
            Ok(fitted) => listed.push(ListedPreset { changes: Some(fitted.changes(|_| return None).len()), ..ListedPreset::from(preset) }),
            // The others can still be used.
            Err(err) => eprintln!("preset {} cannot be used: {err}", preset.name),
        }
    }
    return Ok(listed);
}

/// Every preset of one game, or of all games that are supported here.
fn every_preset(game: Option<&Path>) -> Result<Vec<ListedPreset>, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Tool("the package folders cannot be read; `packages` says why".to_string()))?;
    let packages = match game
    {
        Some(root) => packages.for_game_root(root),
        None => packages,
    };
    let mut listed: Vec<ListedPreset> = Vec::new();
    // The presets a save codec brings itself; most games have none.
    for (package, codec) in SaveCodec::of_packages(&packages)
    {
        match codec.presets()
        {
            Ok(presets) => listed.extend(presets.into_iter().map(|preset| {
                return ListedPreset { package: Some(package.clone()), ..ListedPreset::from(preset) };
            })),
            // The other packages still have theirs.
            Err(err) => eprintln!("package {package}: its save codec does not list presets: {err}"),
        }
    }
    for record in packages.records()
    {
        let layout_path = record.directory.join("save-layout.toml");
        if !matches!(&record.outcome, PackageOutcome::Loaded(_)) || !layout_path.is_file()
        {
            continue;
        }
        let text = fs::read_to_string(&layout_path)
            .map_err(|err| return AppError::Usage(format!("read {}: {err}", layout_path.display())))?;
        let layout = parse_save_layout(&text)
            .map_err(|err| return AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        for format in layout.formats()
        {
            listed.extend(format.preset_texts().into_iter().map(|text| return ListedPreset::of_package(text, &record.id)));
        }
    }
    return Ok(listed);
}

/// What the named presets of the package change in a save, each on top of the
/// ones before it. The fields whose meaning is not verified are named before
/// anything is written.
pub(super) fn edits_of_presets(
    route: &SaveRoute,
    save: &AnnotatedLayout,
    names: &[String],
) -> Result<Vec<(String, String)>, AppError>
{
    let fitted = route.presets_for(save)?;
    let mut wanted = Vec::new();
    for name in names
    {
        let preset = fitted.iter().find(|preset| return preset.text.id == *name);
        wanted.push(preset.ok_or_else(|| return unknown_preset(name, &fitted, &route.package.id))?);
    }
    let edits = edits_in_turn(&wanted);
    let unproven: Vec<&str> = edits.iter().filter(|edit| return edit.is_unproven).map(|edit| return edit.address).collect();
    if !unproven.is_empty()
    {
        eprintln!("{UNPROVEN}: {}", unproven.join(", "));
    }
    return Ok(edits.iter().filter_map(|edit| return Some((edit.address.to_string(), edit.value?.to_string()))).collect());
}

/// The edits left when presets are applied one after another: a later one sets
/// what it wants again, also where the save had it before an earlier one.
fn edits_in_turn<'p>(presets: &[&'p FittedPreset]) -> Vec<PresetChange<'p>>
{
    let mut edits: Vec<PresetChange<'p>> = Vec::new();
    for preset in presets
    {
        let changes = preset.changes(|address| return edits.iter().find(|edit| return edit.address == address).and_then(|edit| return edit.value));
        for change in changes
        {
            edits.retain(|edit| return edit.address != change.address);
            if change.value.is_some()
            {
                edits.push(change);
            }
        }
    }
    return edits;
}

fn unknown_preset(name: &str, fitted: &[FittedPreset], package: &str) -> AppError
{
    let ids: Vec<&str> = fitted.iter().map(|preset| return preset.text.id.as_str()).collect();
    return AppError::Usage(match ids.as_slice()
    {
        [] => format!("package `{package}` has no preset for this save"),
        ids => format!("no preset `{name}` for this save; package `{package}` has {}", ids.join(", ")),
    });
}

/// What the named presets of a game's own save codec change in a save.
pub(super) fn edits_of_builtin_presets(
    codec: &SaveCodec,
    bytes: &[u8],
    names: &[String],
) -> Result<Vec<(String, String)>, AppError>
{
    if names.is_empty()
    {
        return Ok(Vec::new());
    }
    let save = PluginSave::parse(codec.clone(), bytes.to_vec())?;
    let mut edits = Vec::new();
    for name in names
    {
        edits.extend(preset_edits(&save, name)?);
    }
    return Ok(edits);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::save_layout::WantedValue;

    fn preset(id: &str, wanted: &[(&str, &str, bool, bool)]) -> FittedPreset
    {
        let values = wanted.iter().map(|(address, value, is_least, is_held)| {
            return WantedValue {
                address: (*address).to_string(),
                value: (*value).to_string(),
                is_least: *is_least,
                is_held: *is_held,
                is_unproven: false,
            };
        });
        let text = PresetText { id: id.to_string(), name: id.to_string(), description: id.to_string() };
        return FittedPreset::new(text, values.collect());
    }

    fn in_turn(presets: &[&FittedPreset]) -> Vec<(String, Option<String>)>
    {
        let edits = edits_in_turn(presets);
        return edits.iter().map(|edit| return (edit.address.to_string(), edit.value.map(str::to_string))).collect();
    }

    #[test]
    fn a_later_preset_wins_over_an_earlier_one_also_with_what_the_save_had()
    {
        let some = |address: &str, value: &str| return (address.to_string(), Some(value.to_string()));
        // The save has the abilities, and no damage would take them away.
        let abilities = preset("abilities", &[("damage", "0.85", false, true), ("sprint", "1", false, false)]);
        let no_damage = preset("no-damage", &[("damage", "0", false, false)]);
        assert_eq!(in_turn(&[&no_damage, &abilities]), [some("sprint", "1")]);
        assert_eq!(in_turn(&[&abilities, &no_damage]), [some("sprint", "1"), some("damage", "0")]);
        assert_eq!(in_turn(&[&no_damage, &no_damage]), [some("damage", "0")]);

        let rich = preset("rich", &[("cash", "10", true, false)]);
        let richer = preset("richer", &[("cash", "20", true, false)]);
        assert_eq!(in_turn(&[&richer, &rich]), [some("cash", "20")], "at least 10 is no reason to lower it");
        assert_eq!(in_turn(&[&rich, &richer]), [some("cash", "20")]);
    }
}
