//! `saves diff`: how two saves of a game differ, first by the names a player
//! uses and then field by field.

use super::{GAME_FLAG, game_flag_value, print_json_report, usage_error};
use crate::capabilities::save_sheet::{NamedDifference, SaveSheet, ToldValue, named_differences, sheet_of_package};
use crate::prelude::{AppError, BTreeMap, Path, PathBuf, SaveCodec, enumerate, fs, read_save_with};
use crate::workspace::save_editing::route::{SaveCommandRoute, load_route, resolve_save_command_route, unread_save_error};

const NOT_HELD: &str = "(absent)";

/// What two saves of one game hold, by address.
struct BothSaves
{
    package: String,
    left: BTreeMap<String, String>,
    right: BTreeMap<String, String>,
}

/// One field that is not the same in both; `None` where a save has no such field.
struct FieldChange<'s>
{
    address: &'s str,
    left: Option<&'s str>,
    right: Option<&'s str>,
}

impl BothSaves
{
    /// Read both saves with the package of their game. Two saves that are not
    /// read alike have no fields to compare.
    fn read(left: &Path, right: &Path, game: Option<&Path>) -> Result<Self, AppError>
    {
        let read = |path: &Path| -> Result<(SaveCommandRoute, Vec<u8>), AppError> {
            let bytes = fs::read(path)
                .map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
            return Ok((resolve_save_command_route(path, &bytes, game)?, bytes));
        };
        return match (read(left)?, read(right)?)
        {
            ((SaveCommandRoute::Interpreter(route), bytes), (SaveCommandRoute::Interpreter(other), other_bytes))
                if route.package.id == other.package.id && route.save_format_id() == other.save_format_id() =>
            {
                Ok(Self {
                    left: route.named_values(&bytes)?.into_iter().collect(),
                    right: other.named_values(&other_bytes)?.into_iter().collect(),
                    package: route.package.id,
                })
            }
            ((SaveCommandRoute::PackageReader, bytes), (SaveCommandRoute::PackageReader, _)) =>
            {
                let codec = SaveCodec::for_both_saves(left, right, game)?;
                let listed = |path: &Path, codec: SaveCodec| -> Result<BTreeMap<String, String>, AppError> {
                    let entries = enumerate(&read_save_with(codec, path)?)?;
                    return Ok(entries.into_iter().map(|entry| return (entry.address, entry.value)).collect());
                };
                let route = load_route(left, &bytes, game)?.ok_or_else(|| return unread_save_error(left, bytes.len(), game))?;
                Ok(Self { package: route.package.id, left: listed(left, codec.clone())?, right: listed(right, codec)? })
            }
            _ => Err(not_comparable(left, right)),
        };
    }

    fn fields(&self) -> Vec<FieldChange<'_>>
    {
        let mut both: BTreeMap<&str, (Option<&str>, Option<&str>)> = BTreeMap::new();
        for (address, value) in &self.left
        {
            both.entry(address).or_default().0 = Some(value);
        }
        for (address, value) in &self.right
        {
            both.entry(address).or_default().1 = Some(value);
        }
        let changed = both.into_iter().filter(|(_, (left, right))| return left != right);
        return changed.map(|(address, (left, right))| return FieldChange { address, left, right }).collect();
    }

    fn named(&self, sheet: &SaveSheet) -> Vec<NamedDifference>
    {
        let told = |held: &BTreeMap<String, String>| return sheet.told(|address| return held.get(address).map(String::as_str));
        return named_differences(told(&self.left), told(&self.right));
    }
}

/// What to say of two saves that no one layout describes.
pub(super) fn not_comparable(left: &Path, right: &Path) -> AppError
{
    return AppError::Usage(format!(
        "{} and {} are saves of different games or formats, so they have no fields to compare",
        left.display(),
        right.display()
    ));
}

pub(super) fn handle_save_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut saves: Vec<PathBuf> = Vec::new();
    let mut game: Option<PathBuf> = None;
    let mut json = false;
    let mut every_field = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--all" => every_field = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            other if other.starts_with('-') => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
            other => saves.push(PathBuf::from(other)),
        }
    }
    let [left, right] = saves.as_slice() else
    {
        return Err(usage_error("saves diff needs two save files"));
    };
    let both = BothSaves::read(left, right, game.as_deref())?;
    let named = both.named(&sheet_of_package(&both.package)?.unwrap_or_default());
    let fields = both.fields();
    if json
    {
        return print_json_report(&json_of(&named, &fields));
    }
    print_named(&named);
    print_fields(&fields, every_field || named.is_empty(), !named.is_empty());
    return Ok(());
}

fn json_of(named: &[NamedDifference], fields: &[FieldChange<'_>]) -> serde_json::Value
{
    let side = |value: Option<&ToldValue>| {
        return value.map(|value| return serde_json::json!({ "address": value.address, "value": value.value, "told": value.told }));
    };
    let named: Vec<serde_json::Value> = named
        .iter()
        .filter_map(|one| return Some((one.either()?, one)))
        .map(|(value, one)| {
            return serde_json::json!({
                "group": value.group,
                "name": value.name,
                "left": side(one.ours.as_ref()),
                "right": side(one.theirs.as_ref()),
            });
        })
        .collect();
    let fields: Vec<serde_json::Value> = fields
        .iter()
        .map(|field| return serde_json::json!({ "address": field.address, "left": field.left, "right": field.right }))
        .collect();
    return serde_json::json!({ "named": named, "differences": fields });
}

fn told(value: Option<&ToldValue>) -> &str
{
    return value.map_or(NOT_HELD, |value| return value.told.as_str());
}

fn print_named(named: &[NamedDifference])
{
    let lines: Vec<(&ToldValue, String)> = named
        .iter()
        .filter_map(|one| {
            return Some((one.either()?, format!("{} -> {}", told(one.ours.as_ref()), told(one.theirs.as_ref()))));
        })
        .collect();
    let name_width = lines.iter().map(|(value, _)| return value.name.chars().count()).max().unwrap_or(0);
    let change_width = lines.iter().map(|(_, change)| return change.chars().count()).max().unwrap_or(0);
    let mut group = "";
    for (value, change) in &lines
    {
        if group != value.group
        {
            println!("{}{}", if group.is_empty() { "" } else { "\n" }, value.group);
            group = &value.group;
        }
        println!("  {:<name_width$}  {change:<change_width$}  {}", value.name, value.address);
    }
}

fn print_fields(fields: &[FieldChange<'_>], every_field: bool, follows_names: bool)
{
    if fields.is_empty()
    {
        println!("the two saves match on every named field");
        return;
    }
    if follows_names
    {
        let hint = if every_field { ":" } else { "; --all lists them" };
        println!("\n{} fields differ in all{hint}", fields.len());
    }
    for field in fields.iter().filter(|_| return every_field)
    {
        println!("{}: {} -> {}", field.address, field.left.unwrap_or(NOT_HELD), field.right.unwrap_or(NOT_HELD));
    }
}
