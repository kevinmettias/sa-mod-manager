//! The `save-editor.toml` file, strictly parsed.

use crate::prelude::*;
use super::{RecordName, SHEET_FILE, SaveSheet, SheetCondition, SheetField, SheetGroup, SheetValue, ValueNames};
use std::sync::Arc;

/// The names of a field that is yes or no. No list has them: it is a switch.
const YES_NO: &str = "yes-no";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SheetFile
{
    #[serde(default, rename = "names")]
    names: Vec<NamesSchema>,
    #[serde(default, rename = "group")]
    groups: Vec<GroupSchema>,
}

/// What the values of some field are called.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamesSchema
{
    id: String,
    /// `[value, name]`, in the order they are offered.
    values: Vec<(ValueSchema, String)>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ValueSchema
{
    Number(i64),
    Text(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupSchema
{
    name: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default, rename = "value")]
    values: Vec<ValueRowSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ValueRowSchema
{
    name: String,
    #[serde(default)]
    also_called: Vec<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    unit: String,
    field: Option<String>,
    /// One for each column of the group; an empty one leaves its place empty.
    #[serde(default)]
    fields: Vec<String>,
    /// Written with `field`: the game keeps them the same.
    #[serde(default)]
    also: Vec<String>,
    min: Option<f64>,
    max: Option<f64>,
    /// The number beside `min` and `max` that stands for nothing to count.
    none: Option<i64>,
    /// The save has a share of one: 0.15 is shown and typed as 15%.
    #[serde(default)]
    percent: bool,
    names: Option<NamesOfFields>,
    called_by: Option<RecordNameSchema>,
    #[serde(default)]
    when: Vec<SheetCondition>,
}

/// The field that tells what the record of a value is, and what it may say.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordNameSchema
{
    field: String,
    names: String,
}

/// One list of names for every field, or one for each; an empty one is none.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum NamesOfFields
{
    All(String),
    Each(Vec<String>),
}

/// Read a package's `save-editor.toml`.
pub(crate) fn parse_save_sheet(text: &str) -> Result<SaveSheet, AppError>
{
    let file: SheetFile = toml::from_str(text).map_err(|err| return refused(&err.to_string()))?;
    let mut lists: BTreeMap<String, Arc<ValueNames>> = BTreeMap::new();
    for list in file.names
    {
        let id = list.id.clone();
        if id == YES_NO
        {
            return Err(refused(&format!("the names `{YES_NO}` stand for a switch, and need no list")));
        }
        if lists.insert(id.clone(), Arc::new(value_names(list)?)).is_some()
        {
            return Err(refused(&format!("the names `{id}` are given twice")));
        }
    }
    let mut seen = BTreeSet::new();
    let mut groups: Vec<SheetGroup> = Vec::new();
    for group in file.groups
    {
        if groups.iter().any(|other| return other.name == group.name)
        {
            return Err(refused(&format!("there are two groups `{}`", group.name)));
        }
        groups.push(read_group(group, &lists, &mut seen)?);
    }
    return Ok(SaveSheet { groups });
}

fn refused(reason: &str) -> AppError
{
    return AppError::Usage(format!("{SHEET_FILE}: {reason}"));
}

fn value_names(list: NamesSchema) -> Result<ValueNames, AppError>
{
    let mut named: Vec<(String, String)> = Vec::new();
    for (value, name) in list.values
    {
        let value = match value
        {
            ValueSchema::Number(number) => number.to_string(),
            ValueSchema::Text(text) => text,
        };
        if named.iter().any(|(other, _)| return *other == value)
        {
            return Err(refused(&format!("the names `{}` call the value {value} by two names", list.id)));
        }
        named.push((value, name));
    }
    return Ok(ValueNames { named });
}

fn read_group(
    group: GroupSchema,
    lists: &BTreeMap<String, Arc<ValueNames>>,
    seen: &mut BTreeSet<String>,
) -> Result<SheetGroup, AppError>
{
    if group.values.is_empty()
    {
        return Err(refused(&format!("the group `{}` has no value", group.name)));
    }
    let wanted = group.columns.len().max(1);
    let mut values = Vec::new();
    for row in group.values
    {
        let place = format!("`{}` in `{}`", row.name, group.name);
        let value = read_value(row, wanted, lists).map_err(|reason| return refused(&format!("{place} {reason}")))?;
        for field in value.present()
        {
            if let Some(again) = std::iter::once(&field.address).chain(&field.also).find(|address| return !seen.insert((*address).clone()))
            {
                return Err(refused(&format!("{place} has the field `{again}`, which another value has already")));
            }
        }
        values.push(value);
    }
    return Ok(SheetGroup { name: group.name, note: group.note, columns: group.columns, values });
}

/// One value, or what is wrong with it.
fn read_value(row: ValueRowSchema, wanted: usize, lists: &BTreeMap<String, Arc<ValueNames>>) -> Result<SheetValue, String>
{
    let addresses = match (row.field, row.fields.is_empty())
    {
        (Some(field), true) => vec![field],
        (None, false) => row.fields,
        _ => return Err("needs either `field` or `fields`".to_string()),
    };
    if addresses.len() != wanted
    {
        return Err(format!("has {} field(s), and the group has {wanted} column(s)", addresses.len()));
    }
    if addresses.iter().all(|address| return address.is_empty())
    {
        return Err("names no field".to_string());
    }
    if !row.also.is_empty() && addresses.len() > 1
    {
        return Err("has `also`, which goes with a single `field`".to_string());
    }
    let limits = match (row.min, row.max)
    {
        (None, None) => None,
        (Some(min), Some(max)) if min < max => Some([min, max]),
        (Some(_), Some(_)) => return Err("has a `min` that is not below its `max`".to_string()),
        _ => return Err("needs both `min` and `max`, or neither".to_string()),
    };
    let none = match (row.none, limits)
    {
        (None, _) => None,
        (Some(_), None) => return Err("has a `none`, which goes with `min` and `max`".to_string()),
        // cast: allow a number of a package file, compared with its limits
        (Some(none), Some([min, max])) if (min..=max).contains(&(none as f64)) => return Err("has a `none` between its `min` and its `max`".to_string()),
        (Some(none), Some(_)) => Some(none.to_string()),
    };
    if row.percent && (limits.is_none() || none.is_some() || row.names.is_some())
    {
        return Err("is a `percent`, which goes with `min` and `max` and with neither `none` nor `names`".to_string());
    }
    let is_percent = row.percent;
    let ids = match row.names
    {
        None => vec![String::new(); addresses.len()],
        Some(NamesOfFields::All(id)) => vec![id; addresses.len()],
        Some(NamesOfFields::Each(ids)) => ids,
    };
    if ids.len() != addresses.len()
    {
        return Err(format!("has {} list(s) of names for {} field(s)", ids.len(), addresses.len()));
    }
    let list_of = |id: &str| -> Result<Arc<ValueNames>, String> {
        return lists.get(id).map(Arc::clone).ok_or_else(|| return format!("asks for the names `{id}`, which are not in the file"));
    };
    let mut fields = Vec::new();
    for (address, id) in addresses.into_iter().zip(ids)
    {
        let is_switch = id == YES_NO;
        let names = if is_switch || id.is_empty() { None } else { Some(list_of(&id)?) };
        fields.push((!address.is_empty()).then(|| {
            return SheetField { address, also: row.also.clone(), limits, none: none.clone(), is_percent, names, is_switch };
        }));
    }
    let called_by = match row.called_by
    {
        None => None,
        Some(record) => Some(RecordName { address: record.field, names: list_of(&record.names)? }),
    };
    if row.also_called.iter().any(|name| return name.trim().is_empty())
    {
        return Err(format!("`{}` is also called by an empty name", row.name));
    }
    if let Some(fault) = row.when.iter().find_map(SheetCondition::fault)
    {
        return Err(fault);
    }
    return Ok(SheetValue {
        name: row.name,
        also_called: row.also_called,
        called_by,
        when: row.when,
        note: row.note,
        unit: row.unit,
        fields,
    });
}
