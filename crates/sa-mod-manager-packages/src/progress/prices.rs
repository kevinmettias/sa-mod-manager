//! `prices.toml`: what the things of the checklist cost, and the money in the
//! save that pays for them. An item that nobody can pay for yet is open all the
//! same, but it says how much is missing.

mod schema;

use crate::prelude::*;
use super::save_fields::SaveFields;
use super::state::ItemState;

pub use self::schema::parse_prices;

/// What a package says about money.
#[derive(Clone, Debug)]
pub struct Prices
{
    /// What stands before an amount, such as `$`.
    sign: String,
    purses: Vec<Purse>,
    tags: Vec<PriceTag>,
}

/// Money that the save holds.
#[derive(Clone, Debug)]
struct Purse
{
    /// Whose it is, in a game with several characters.
    name: Option<String>,
    field: String,
    /// What the save has to show for it to pay, such as that its owner is alive.
    only_if: Option<ItemState>,
    /// Where more of it waits to be fetched.
    stash: Option<Stash>,
}

/// Money that lies somewhere for the player to fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stash
{
    field: String,
    /// Such as `in the crib`.
    place: String,
}

/// How much of the money has to be fetched first, and where it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stashed
{
    pub amount: u64,
    pub place: String,
}

/// What some items cost.
#[derive(Clone, Debug)]
struct PriceTag
{
    /// `category/item`, as the story names them.
    items: Vec<String>,
    costs: u64,
    /// The purses that can pay for them.
    buyers: Vec<usize>,
    /// What the save has to show for this price to be the one, such as a mod.
    only_if: Option<ItemState>,
}

/// What an item costs, and the most that somebody who can buy it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Price
{
    pub costs: u64,
    /// All of it, with what is stashed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stashed: Option<Stashed>,
    /// Who has it, in a game with several characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
    #[serde(skip)]
    pub(super) sign: String,
}

/// What everything of one category that is still for sale costs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShoppingList
{
    pub things: usize,
    pub costs: u64,
    /// What there is to pay with, where one purse pays for all of it.
    held: Option<u64>,
    stashed: Option<Stashed>,
    sign: String,
}

impl Purse
{
    /// All the money that it can pay with, and how much of that is stashed.
    fn held(&self, fields: &SaveFields<'_>) -> Option<(u64, Option<Stashed>)>
    {
        if self.only_if.as_ref().is_some_and(|state| return state.evaluate(fields) != Some(true))
        {
            return None;
        }
        let amount_in = |field: &str| {
            let held = fields.value(field)?.as_f64()?;
            // A debt is no money, and cents buy nothing here.
            // cast: allow a whole number that is not negative, far below the limit of u64
            return Some(held.max(0.0).floor() as u64);
        };
        let held = amount_in(&self.field)?;
        let stashed = self.stash.as_ref().and_then(|stash| {
            let amount = amount_in(&stash.field).filter(|amount| return *amount > 0)?;
            return Some(Stashed { amount, place: stash.place.clone() });
        });
        return Some((stashed.as_ref().map_or(held, |stashed| return held.saturating_add(stashed.amount)), stashed));
    }
}

impl Prices
{
    /// The states that are read from the save, for the index of its arrays.
    pub(super) fn states(&self) -> impl Iterator<Item = &ItemState>
    {
        let of_purses = self.purses.iter().filter_map(|purse| return purse.only_if.as_ref());
        return self.tags.iter().filter_map(|tag| return tag.only_if.as_ref()).chain(of_purses);
    }

    /// What everything costs in this save, by its key. Of two prices for the same
    /// item the later one counts, where the save shows what it asks for.
    pub(super) fn in_save(&self, fields: &SaveFields<'_>) -> BTreeMap<String, Price>
    {
        let mut prices = BTreeMap::new();
        for tag in &self.tags
        {
            if tag.only_if.as_ref().is_some_and(|state| return state.evaluate(fields) != Some(true))
            {
                continue;
            }
            let mut richest: Option<((u64, Option<Stashed>), &Purse)> = None;
            for purse in tag.buyers.iter().filter_map(|buyer| return self.purses.get(*buyer))
            {
                if let Some(held) = purse.held(fields)
                    && richest.as_ref().is_none_or(|((most, _), _)| return held.0 > *most)
                {
                    richest = Some((held, purse));
                }
            }
            let holder = richest.as_ref().and_then(|(_, purse)| return purse.name.clone());
            let (held, stashed) = richest.map_or((None, None), |((held, stashed), _)| return (Some(held), stashed));
            let price = Price {
                costs: tag.costs,
                held,
                stashed,
                holder,
                sign: self.sign.clone(),
            };
            prices.extend(tag.items.iter().map(|item| return (item.clone(), price.clone())));
        }
        return prices;
    }
}

impl Price
{
    /// How much is missing; nothing when it can be paid, or nobody knows.
    pub fn missing(&self) -> Option<u64>
    {
        return self.costs.checked_sub(self.held?).filter(|missing| return *missing > 0);
    }

    /// `$24,140 short`, for a few words beside the name.
    pub(super) fn missing_in_words(&self) -> Option<String>
    {
        return self.missing().map(|missing| return format!("{} short", amount(&self.sign, missing)));
    }

    /// `$24,140 short of $30,000`, for a line with the room.
    pub(super) fn missing_of_all_in_words(&self) -> Option<String>
    {
        return self.missing_in_words().map(|missing| return format!("{missing} of {}", self.costs_in_words()));
    }

    /// `$30,000`.
    pub(super) fn costs_in_words(&self) -> String
    {
        return amount(&self.sign, self.costs);
    }

    /// `$30,000, and you have $5,860`.
    pub(super) fn in_words(&self) -> String
    {
        let costs = self.costs_in_words();
        let Some(held) = self.held
        else
        {
            return costs;
        };
        let held = held_in_words(&self.sign, held, self.stashed.as_ref());
        return match &self.holder
        {
            Some(holder) => format!("{costs}, and {holder} has {held}"),
            None => format!("{costs}, and you have {held}"),
        };
    }
}

impl ShoppingList
{
    /// The sum of these prices; nothing where nothing is for sale.
    pub(super) fn of<'p>(prices: impl Iterator<Item = &'p Price>) -> Option<Self>
    {
        let mut list: Option<Self> = None;
        for price in prices
        {
            // Two characters who each have some do not pay together.
            let held = price.held.filter(|_| return price.holder.is_none());
            let sum = list.get_or_insert_with(|| {
                return Self { things: 0, costs: 0, held, stashed: price.stashed.clone(), sign: price.sign.clone() };
            });
            sum.things = sum.things.saturating_add(1);
            sum.costs = sum.costs.saturating_add(price.costs);
        }
        return list;
    }

    /// `the 32 still for sale cost $1,033,000 in all, and you have $5,860`.
    pub fn in_words(&self) -> String
    {
        let costs = amount(&self.sign, self.costs);
        let sum = if self.things == 1 { format!("the one still for sale costs {costs}") } else { format!("the {} still for sale cost {costs} in all", self.things) };
        return match self.held
        {
            Some(held) => format!("{sum}, and you have {}", held_in_words(&self.sign, held, self.stashed.as_ref())),
            None => sum,
        };
    }
}

/// `$38,544, $13,500 of it in the crib`.
fn held_in_words(sign: &str, held: u64, stashed: Option<&Stashed>) -> String
{
    let held = amount(sign, held);
    return match stashed
    {
        Some(stashed) => format!("{held}, {} of it {}", amount(sign, stashed.amount), stashed.place),
        None => held,
    };
}

/// `$1,033,000`.
pub(super) fn amount(sign: &str, number: u64) -> String
{
    let digits = number.to_string();
    let mut told = sign.to_string();
    for (at, digit) in digits.chars().enumerate()
    {
        if at > 0 && digits.len().saturating_sub(at).is_multiple_of(3)
        {
            told.push(',');
        }
        told.push(digit);
    }
    return told;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn an_amount_is_written_in_groups_of_three()
    {
        for (number, told) in [(0, "$0"), (860, "$860"), (5860, "$5,860"), (150_000, "$150,000"), (1_033_000, "$1,033,000")]
        {
            assert_eq!(amount("$", number), told);
        }
    }

    #[test]
    fn a_list_of_what_several_can_buy_names_no_single_purse()
    {
        let price = |held: u64, holder: Option<&str>| return Price {
            costs: 200_000,
            held: Some(held),
            stashed: None,
            holder: holder.map(str::to_string),
            sign: "$".to_string(),
        };
        let told = |prices: &[Price]| return ShoppingList::of(prices.iter()).map(|list| return list.in_words());
        assert_eq!(told(&[]), None);
        assert_eq!(told(&[price(10, None)]).as_deref(), Some("the one still for sale costs $200,000, and you have $10"));
        let several = [price(10, Some("Franklin")), price(20, Some("Trevor"))];
        assert_eq!(told(&several).as_deref(), Some("the 2 still for sale cost $400,000 in all"));
    }
}
