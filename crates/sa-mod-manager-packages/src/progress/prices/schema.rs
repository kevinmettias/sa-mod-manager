//! The `prices.toml` file, strictly parsed. Everything with a price has to be an
//! item of the checklist, and every buyer has to have a purse.

use crate::prelude::*;
use super::{PriceTag, Prices, Purse, Stash};
use super::super::schema::ProgressLayout;
use super::super::state_schema::{StateSchema, resolve_event_state};
use super::super::story::item_key;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PricesFile
{
    sign: String,
    #[serde(default, rename = "purse")]
    purses: Vec<PurseSchema>,
    #[serde(default, rename = "price")]
    prices: Vec<PriceSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PurseSchema
{
    name: Option<String>,
    field: String,
    only_if: Option<StateSchema>,
    stash: Option<StashSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StashSchema
{
    field: String,
    place: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PriceSchema
{
    items: Vec<String>,
    costs: u64,
    /// The names of the purses that can pay; left out, all of them.
    #[serde(default)]
    buyers: Vec<String>,
    only_if: Option<StateSchema>,
}

/// Read a package's `prices.toml` for its checklist.
pub fn parse_prices(text: &str, progress: &ProgressLayout) -> Result<Prices, AppError>
{
    let file: PricesFile = toml::from_str(text).map_err(|err| return invalid(&err.to_string()))?;
    if file.prices.is_empty()
    {
        return Err(invalid("it declares no [[price]] table"));
    }
    let purses = read_purses(file.purses)?;
    let known: BTreeSet<String> = progress
        .categories
        .iter()
        .flat_map(|category| return category.items.iter().map(|item| return item_key(&category.id, &item.id)))
        .collect();
    let mut priced = BTreeSet::new();
    let mut tags = Vec::with_capacity(file.prices.len());
    for price in file.prices
    {
        tags.push(read_tag(price, &purses, &known, &mut priced)?);
    }
    return Ok(Prices { sign: file.sign, purses, tags });
}

fn invalid(reason: &str) -> AppError
{
    return AppError::Usage(format!("prices.toml: {reason}"));
}

fn read_purses(schemas: Vec<PurseSchema>) -> Result<Vec<Purse>, AppError>
{
    if schemas.is_empty()
    {
        return Err(invalid("it declares no [[purse]] table"));
    }
    let is_one_of_several = schemas.len() > 1;
    let mut names = BTreeSet::new();
    let mut purses = Vec::with_capacity(schemas.len());
    for schema in schemas
    {
        if schema.field.is_empty()
        {
            return Err(invalid("a purse needs a `field`"));
        }
        let name = schema.name.filter(|name| return !name.trim().is_empty());
        if is_one_of_several && !name.as_ref().is_some_and(|name| return names.insert(name.clone()))
        {
            return Err(invalid(&format!("the purse `{}` needs a name of its own, as there are several", schema.field)));
        }
        let only_if = schema.only_if.map(|state| return resolve_event_state("purse", &state)).transpose()?;
        if schema.stash.as_ref().is_some_and(|stash| return stash.field.is_empty() || stash.place.trim().is_empty())
        {
            return Err(invalid("a `stash` needs a `field` and a `place`"));
        }
        let stash = schema.stash.map(|stash| return Stash { field: stash.field, place: stash.place });
        purses.push(Purse { name, field: schema.field, only_if, stash });
    }
    return Ok(purses);
}

/// One price. Without `only_if` it is the usual one, of which an item has one.
fn read_tag(
    price: PriceSchema,
    purses: &[Purse],
    known: &BTreeSet<String>,
    priced: &mut BTreeSet<String>,
) -> Result<PriceTag, AppError>
{
    if price.items.is_empty() || price.costs == 0
    {
        return Err(invalid("a price needs `items`, and `costs` above 0"));
    }
    for item in &price.items
    {
        if !known.contains(item)
        {
            return Err(invalid(&format!("it names `{item}`, which the checklist does not have")));
        }
        let is_first = priced.insert(item.clone());
        if is_first == price.only_if.is_some()
        {
            let reason = if is_first { "has a price with `only_if` before its usual one" } else { "has two prices without `only_if`" };
            return Err(invalid(&format!("`{item}` {reason}")));
        }
    }
    let mut buyers = Vec::with_capacity(price.buyers.len());
    for buyer in &price.buyers
    {
        let purse = purses.iter().position(|purse| return purse.name.as_ref() == Some(buyer));
        buyers.push(purse.ok_or_else(|| return invalid(&format!("the buyer `{buyer}` has no [[purse]] of that name")))?);
    }
    if buyers.is_empty()
    {
        buyers.extend(0..purses.len());
    }
    let only_if = price.only_if.map(|state| return resolve_event_state("price", &state)).transpose()?;
    return Ok(PriceTag { items: price.items, costs: price.costs, buyers, only_if });
}
