//! Which gang holds each part of the city in a save, for the map to colour. The
//! package names the gangs and their colours, the checklist category that counts
//! the territories, and where a territory's record in the save says who has it.

use super::NamedArea;
use super::explored::outlines_of;
use super::record_items::IdsOf;
use crate::prelude::*;
use crate::progress::{ItemFields, ProgressCategory, ProgressLayout, ProgressReport, record_of};
use crate::save_layout::annotated::AnnotatedLayout;

/// One gang that can hold a territory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gang
{
    pub name: String,
    /// Red, green and blue.
    pub color: [u8; 3],
    /// The player's own.
    pub is_yours: bool,
}

/// What in a territory's record says that a gang has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hold
{
    /// The record's owner has this number.
    Owner(i64),
    /// This field of the record is its strength there, and the strongest has it.
    Strength(String),
    /// It has everything in these districts that the player has not won. The player's
    /// own gang starts with none.
    Districts(Vec<String>),
}

/// The package's word on the territories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerritorySpec
{
    /// The checklist categories whose items win them.
    pub categories: Vec<String>,
    /// The items are the territories themselves. Without this they are things to do that
    /// win the ground around them, and have places of their own.
    pub is_of_items: bool,
    /// The codec whose areas are their outlines, by the ids of the items.
    pub codec: String,
    pub ids: IdsOf,
    /// The field of a record with the number of its owner.
    pub owner: Option<String>,
    pub gangs: Vec<(Gang, Hold)>,
}

/// One territory in one save.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Territory
{
    pub category: String,
    pub item: String,
    pub name: String,
    /// The gang that has it, by its place in the list; nothing when nobody has.
    pub holder: Option<usize>,
    /// Empty for one that a flat map cannot show.
    #[serde(skip)]
    pub outlines: Vec<Vec<[f64; 2]>>,
}

/// All of them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Territories
{
    /// The checklist category whose items are the territories. None when they are won
    /// by things to do, which have places of their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub gangs: Vec<Gang>,
    pub held: Vec<Territory>,
    /// Why none of them counts at this point of the story.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_counted: Option<String>,
}

impl Territories
{
    /// The gang that has a territory.
    pub fn holder_of(&self, territory: &Territory) -> Option<&Gang>
    {
        return self.gangs.get(territory.holder?);
    }

    /// The territory a place is in.
    pub fn at(&self, world: [f64; 2]) -> Option<&Territory>
    {
        let is_around = |territory: &&Territory| {
            return territory.outlines.iter().any(|outline| return super::areas::is_inside(outline, world));
        };
        return self.held.iter().find(is_around);
    }

    /// How many each gang has, the player's own first, then the most. A gang
    /// without any is left out, but for the player's.
    pub fn counts(&self) -> Vec<(&Gang, usize)>
    {
        let held_by = |index: usize| return self.held.iter().filter(|territory| return territory.holder == Some(index)).count();
        let mut counts: Vec<(&Gang, usize)> =
            self.gangs.iter().enumerate().map(|(index, gang)| return (gang, held_by(index))).collect();
        counts.retain(|(gang, count)| return gang.is_yours || *count > 0);
        counts.sort_by_key(|(gang, count)| return (!gang.is_yours, std::cmp::Reverse(*count)));
        return counts;
    }
}

/// What a save says about the territories of a map, whose outlines were read
/// from the game before, by the category of the items they are named after.
pub(super) fn territories_in(
    spec: &TerritorySpec,
    outlines: &BTreeMap<String, Vec<NamedArea>>,
    progress: &ProgressLayout,
    report: &ProgressReport,
    annotated: &AnnotatedLayout,
) -> Option<Territories>
{
    let mut held = Vec::new();
    let mut not_counted = None;
    let mut is_known = false;
    for definition in progress.categories.iter().filter(|category| return spec.categories.contains(&category.id))
    {
        let outlines = outlines.get(&definition.id).map(Vec::as_slice).unwrap_or_default();
        let (territories, reason) = held_in(spec, definition, outlines, progress, report, annotated);
        held.extend(territories);
        not_counted = not_counted.or(reason);
        is_known = true;
    }
    return is_known.then(|| {
        return Territories {
            category: spec.categories.first().filter(|_| return spec.is_of_items).cloned(),
            gangs: spec.gangs.iter().map(|(gang, _)| return gang.clone()).collect(),
            held,
            not_counted,
        };
    });
}

/// The territories that the items of one category win, and why none of them counts.
fn held_in(
    spec: &TerritorySpec,
    definition: &ProgressCategory,
    outlines: &[NamedArea],
    progress: &ProgressLayout,
    report: &ProgressReport,
    annotated: &AnnotatedLayout,
) -> (Vec<Territory>, Option<String>)
{
    let standing = report.categories.iter().find(|category| return category.id == definition.id);
    let records = ItemFields::read(progress, annotated).places_in(&definition.id);
    let values: BTreeMap<&str, &serde_json::Value> =
        annotated.fields.iter().map(|field| return (field.path.as_str(), &field.value)).collect();
    // While none counts, the checklist wins none for the player; the save's own
    // numbers still say who is there.
    let not_counted = standing.and_then(|standing| return standing.not_counted.clone());
    let is_judged = standing.is_some() && not_counted.is_none();
    let yours = spec.gangs.iter().position(|(gang, _)| return gang.is_yours);
    let held = definition.items.iter().enumerate().map(|(index, item)| {
        // The checklist's rule for the player's own goes before the numbers.
        let is_won = standing.and_then(|standing| return standing.item_states.get(index).copied().flatten()) == Some(true);
        let record = records.get(&item.id).map(|place| return record_of(place).unwrap_or(place));
        let number = |field: &str| return values.get(format!("{}.{field}", record?).as_str())?.as_i64();
        let district = outlines.iter().find(|area| return area.name == item.id).and_then(|area| return area.region.as_deref());
        return Territory {
            category: definition.id.clone(),
            item: item.id.clone(),
            name: item.name.clone(),
            holder: yours.filter(|_| return is_won).or_else(|| return spec.holder(number, district, is_judged)),
            outlines: outlines_of(outlines, &item.id),
        };
    });
    // Not every thing to do wins ground.
    let held = held.filter(|territory| return spec.is_of_items || !territory.outlines.is_empty());
    return (held.collect(), not_counted);
}

impl TerritorySpec
{
    /// The gang that a record gives a territory to. Once the checklist has judged
    /// that it is not the player's, only a rival can be the strongest.
    fn holder(&self, number: impl Fn(&str) -> Option<i64>, district: Option<&str>, is_judged: bool) -> Option<usize>
    {
        let owner = self.owner.as_deref().and_then(&number);
        let mut strongest: Option<(i64, usize)> = None;
        for (index, (gang, hold)) in self.gangs.iter().enumerate()
        {
            match hold
            {
                Hold::Owner(value) if owner == Some(*value) => return Some(index),
                Hold::Districts(names) if district.is_some_and(|district| return names.iter().any(|name| return name == district)) => return Some(index),
                Hold::Strength(field) if !(is_judged && gang.is_yours) =>
                {
                    let strength = number(field).unwrap_or(0);
                    if strength > strongest.map_or(0, |(most, _)| return most)
                    {
                        strongest = Some((strength, index));
                    }
                }
                Hold::Owner(_) | Hold::Strength(_) | Hold::Districts(_) =>
                {}
            }
        }
        return strongest.map(|(_, index)| return index);
    }
}

/// `[territories]` as the package writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TerritoriesSchema
{
    category: Option<String>,
    #[serde(default)]
    won_by: Vec<String>,
    outlines: OutlinesSchema,
    owner: Option<String>,
    #[serde(rename = "gang")]
    gangs: Vec<GangSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OutlinesSchema
{
    pub(super) codec: String,
    #[serde(default)]
    pub(super) ids: IdsOf,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GangSchema
{
    name: String,
    color: String,
    #[serde(default)]
    yours: bool,
    owner_is: Option<i64>,
    strength: Option<String>,
    #[serde(default)]
    districts: Vec<String>,
}

pub(super) fn parse_territories(schema: TerritoriesSchema) -> Result<TerritorySpec, AppError>
{
    let wrong = |reason: String| return AppError::Usage(format!("world-map.toml territories: {reason}"));
    let is_of_items = schema.category.is_some();
    let categories = match (schema.category, schema.won_by)
    {
        (Some(category), won_by) if won_by.is_empty() => vec![category],
        (None, won_by) => won_by,
        (Some(_), _) => return Err(wrong("either a `category` or `won_by`".to_string())),
    };
    if categories.is_empty() || categories.iter().any(String::is_empty) || schema.outlines.codec.is_empty()
    {
        return Err(wrong("they need a `category` or `won_by`, and `outlines` with a `codec`".to_string()));
    }
    if schema.gangs.iter().filter(|gang| return gang.yours).count() != 1
    {
        return Err(wrong("exactly one gang is `yours`".to_string()));
    }
    let has_owner = schema.owner.is_some();
    let has_districts = !has_owner && schema.gangs.iter().any(|gang| return !gang.districts.is_empty());
    let gangs = schema.gangs.into_iter().map(|gang| {
        let hold = match (gang.owner_is, gang.strength)
        {
            (Some(value), None) if has_owner => Hold::Owner(value),
            (None, Some(field)) if !has_owner && !has_districts && !field.is_empty() => Hold::Strength(field),
            (None, None) if has_districts && (gang.yours || !gang.districts.is_empty()) => Hold::Districts(gang.districts),
            _ =>
            {
                let needs = "`owner_is` beside an `owner` field, or without one either `strength` or `districts` like the others";
                return Err(wrong(format!("gang `{}` needs {needs}", gang.name)));
            }
        };
        let color = parse_color(&gang.color)
            .ok_or_else(|| return wrong(format!("the color `{}` of `{}` is not written as `#46C800`", gang.color, gang.name)))?;
        return Ok((Gang { name: gang.name, color, is_yours: gang.yours }, hold));
    });
    return Ok(TerritorySpec {
        categories,
        is_of_items,
        ids: schema.outlines.ids,
        codec: schema.outlines.codec,
        gangs: gangs.collect::<Result<_, _>>()?,
        owner: schema.owner,
    });
}

/// The three numbers of `#46C800`.
pub(crate) fn parse_color(text: &str) -> Option<[u8; 3]>
{
    let digits = text.strip_prefix('#').filter(|digits| return digits.len() == 6)?;
    let part = |from: usize| return u8::from_str_radix(digits.get(from..from.checked_add(2)?)?, 16).ok();
    return Some([part(0)?, part(2)?, part(4)?]);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn parsed(text: &str) -> Result<TerritorySpec, String>
    {
        let schema = toml::from_str(text).map_err(|err| return err.to_string())?;
        return parse_territories(schema).map_err(|err| return err.to_string());
    }

    const HEAD: &str = "category = \"turf\"\noutlines = { codec = \"demo.turf\" }\n";

    #[test]
    fn the_owners_number_says_who_has_a_territory()
    {
        let spec = parsed(&format!(
            "{HEAD}owner = \"team\"\ngang = [ {{ name = \"Us\", color = \"#8000FF\", yours = true, owner_is = 0 }}, \
             {{ name = \"Them\", color = \"#FF0000\", owner_is = 3 }} ]"
        ))
        .expect("it parses");
        assert_eq!(spec.gangs.first().map(|(gang, _)| return gang.color), Some([128, 0, 255]));
        let holder = |team: i64| return spec.holder(|field| return (field == "team").then_some(team), None, true);
        assert_eq!([holder(0), holder(3), holder(7)], [Some(0), Some(1), None], "team 7 is no gang");
    }

    #[test]
    fn without_an_owner_the_strongest_rival_has_it()
    {
        let spec = parsed(&format!(
            "{HEAD}gang = [ {{ name = \"Us\", color = \"#00FF00\", yours = true, strength = \"a\" }}, \
             {{ name = \"Them\", color = \"#FF0000\", strength = \"b\" }}, {{ name = \"Others\", color = \"#0000FF\", strength = \"c\" }} ]"
        ))
        .expect("it parses");
        let holder = |strengths: [i64; 3], is_judged: bool| {
            let number = |field: &str| {
                return ["a", "b", "c"].iter().zip(strengths).find(|(name, _)| return **name == field).map(|(_, strength)| return strength);
            };
            return spec.holder(number, None, is_judged);
        };
        assert_eq!(holder([30, 10, 20], true), Some(2), "the checklist says when it is the player's");
        assert_eq!(holder([5, 0, 0], true), None);
        assert_eq!(holder([30, 10, 20], false), Some(0), "nothing counts yet, so the numbers decide");
    }

    #[test]
    fn a_gang_can_hold_all_of_a_district()
    {
        let spec = parsed(
            "won_by = [\"shops\", \"races\"]\noutlines = { codec = \"demo.blocks\", ids = \"records\" }\n\
             gang = [ { name = \"Us\", color = \"#8000FF\", yours = true }, { name = \"Them\", color = \"#FF0000\", districts = [\"Harbour\", \"Hills\"] } ]",
        )
        .expect("it parses");
        assert_eq!((spec.categories.as_slice(), spec.is_of_items), (["shops".to_string(), "races".to_string()].as_slice(), false));
        let holder = |district| return spec.holder(|_| return None, district, true);
        assert_eq!([holder(Some("Hills")), holder(Some("Airport")), holder(None)], [Some(1), None, None]);
    }

    #[test]
    fn a_table_that_cannot_be_right_is_refused_with_the_reason()
    {
        let one = |gang: &str| return parsed(&format!("{HEAD}gang = [ {{ name = \"Us\", {gang} }} ]")).expect_err(gang);
        assert!(one("color = \"#00FF00\", strength = \"a\"").contains("`yours`"));
        assert!(one("color = \"green\", yours = true, strength = \"a\"").contains("`#46C800`"));
        assert!(one("color = \"#00FF00\", yours = true, owner_is = 1").contains("`owner`"));
        assert!(one("color = \"#00FF00\", yours = true").contains("`districts`"));
        let twice = parsed("category = \"a\"\nwon_by = [\"b\"]\noutlines = { codec = \"c\" }\ngang = []").expect_err("both");
        assert!(twice.contains("either"), "{twice}");
    }
}
