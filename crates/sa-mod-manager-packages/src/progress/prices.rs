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
    /// What stands before an amount: `$`.
    #[serde(skip)]
    pub sign: String,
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
    /// How many of them can be bought now, and how many of those the money is
    /// enough for when the cheapest are bought first.
    buyable: usize,
    affordable: usize,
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

    /// `$30,000`.
    pub fn costs_in_words(&self) -> String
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
    /// The sum of these prices, each with whether it can be paid now; nothing where
    /// nothing is for sale.
    pub fn of<'p>(prices: impl Iterator<Item = (&'p Price, bool)>) -> Option<Self>
    {
        let prices: Vec<(&Price, bool)> = prices.collect();
        let (first, _) = prices.first()?;
        // Two characters who each have some do not pay together.
        let held = first.held.filter(|_| return first.holder.is_none());
        let mut now: Vec<u64> = prices.iter().filter(|(_, is_now)| return *is_now).map(|(price, _)| return price.costs).collect();
        now.sort_unstable();
        let mut spent = 0_u64;
        let bought = now.iter().take_while(|costs| {
            spent = spent.saturating_add(**costs);
            return held.is_some_and(|held| return spent <= held);
        });
        return Some(Self {
            things: prices.len(),
            costs: prices.iter().fold(0, |sum: u64, (price, _)| return sum.saturating_add(price.costs)),
            held,
            stashed: first.stashed.clone(),
            affordable: bought.count(),
            buyable: now.len(),
            sign: first.sign.clone(),
        });
    }

    /// `enough for 2 of the 6 that can be bought now`. Of a single thing the price
    /// has said it.
    fn reach_in_words(&self) -> Option<String>
    {
        self.held.filter(|_| return self.things > 1 && self.buyable > 0)?;
        return Some(match (self.affordable, self.buyable)
        {
            (0, _) => "not enough for any that can be bought now".to_string(),
            (1, 1) => "enough for the one that can be bought now".to_string(),
            (affordable, buyable) if affordable == buyable => format!("enough for all {buyable} that can be bought now"),
            (affordable, buyable) => format!("enough for {affordable} of the {buyable} that can be bought now"),
        });
    }

    /// How many of those that can be bought now the money is enough for, the cheapest
    /// first; nothing where nobody knows how much there is.
    #[must_use]
    pub fn within_reach(&self) -> Option<usize>
    {
        return self.held.map(|_| return self.affordable);
    }

    /// What all of it costs: `$1,033,000`.
    pub fn sum_in_words(&self) -> String
    {
        return amount(&self.sign, self.costs);
    }

    /// `the 32 still for sale cost $1,033,000 in all, and you have $5,860: not enough
    /// for any that can be bought now`.
    pub fn in_words(&self) -> String
    {
        let costs = amount(&self.sign, self.costs);
        let sum = if self.things == 1 { format!("the one still for sale costs {costs}") } else { format!("the {} still for sale cost {costs} in all", self.things) };
        return match self.held
        {
            Some(held) =>
            {
                let reach = self.reach_in_words().map_or_else(String::new, |reach| return format!(": {reach}"));
                format!("{sum}, and you have {}{reach}", held_in_words(&self.sign, held, self.stashed.as_ref()))
            }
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
        let told = |prices: &[Price]| return ShoppingList::of(prices.iter().map(|price| return (price, true))).map(|list| return list.in_words());
        assert_eq!(told(&[]), None);
        assert_eq!(told(&[price(10, None)]).as_deref(), Some("the one still for sale costs $200,000, and you have $10"));
        let several = [price(10, Some("Franklin")), price(20, Some("Trevor"))];
        assert_eq!(told(&several).as_deref(), Some("the 2 still for sale cost $400,000 in all"));
    }

    #[test]
    fn a_list_tells_how_many_the_money_is_enough_for()
    {
        let told = |held: u64, things: &[(u64, bool)]| {
            let prices: Vec<(Price, bool)> = things
                .iter()
                .map(|(costs, is_now)| return (Price { costs: *costs, held: Some(held), stashed: None, holder: None, sign: "$".to_string() }, *is_now))
                .collect();
            let list = ShoppingList::of(prices.iter().map(|(price, is_now)| return (price, *is_now)))?;
            assert_eq!(list.within_reach(), Some(list.affordable));
            return list.in_words().split_once(": ").map(|(_, reach)| return reach.to_string());
        };
        let houses = [(50, true), (10, true), (20, true), (5, false)];
        assert_eq!(told(9, &houses).as_deref(), Some("not enough for any that can be bought now"), "the cheapest of all has to wait");
        assert_eq!(told(30, &houses).as_deref(), Some("enough for 2 of the 3 that can be bought now"));
        assert_eq!(told(80, &houses).as_deref(), Some("enough for all 3 that can be bought now"));
        assert_eq!(told(80, &[(50, true), (60, false)]).as_deref(), Some("enough for the one that can be bought now"));
        assert_eq!(told(80, &[(50, false), (60, false)]), None, "nothing can be bought now");
        assert_eq!(told(80, &[(50, true)]), None, "one price says it by itself");
    }
}
