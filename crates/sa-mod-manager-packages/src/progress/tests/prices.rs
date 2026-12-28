//! Prices: what an item costs, whose money counts, and what is refused.

use super::*;
use crate::progress::prices::parse_prices;

const CHECKLIST: &str = r#"
[[category]]
id = "houses"
name = "Houses"
item = [
    { id = "hut", name = "Hut", state = { field = "jumps[0].completed" } },
    { id = "villa", name = "Villa", state = { field = "jumps[1].completed" } },
]
"#;

const PRICES: &str = r#"
sign = "$"

[[purse]]
name = "Ann"
field = "progress.percent_complete"

[[purse]]
name = "Bob"
field = "counters.snapshots"

[[price]]
items = ["houses/hut"]
costs = 40

[[price]]
items = ["houses/villa"]
costs = 5000
buyers = ["Ann"]

[[price]]
items = ["houses/villa"]
costs = 7000
buyers = ["Ann"]
only_if = { field = "flags.count", equals = 1 }
"#;

const STORY: &str = r#"
[[available]]
items = ["houses/*"]
"#;

/// A save in which Ann and Bob have so much, with the mod that raises a price or without.
fn report(prices: &str, ann: i32, bob_in_cents: u32, is_modded: bool) -> ProgressReport
{
    let flags = [u8::from(is_modded), 0, 0, 0];
    let bytes = [&flags[..], &ann.to_le_bytes()[..], &bob_in_cents.to_le_bytes()[..], &[0u8; 20][..]].concat();
    let in_cents = SAVE_LAYOUT.replacen("type = \"u32\"", "type = \"u32\"\nscale = 0.01", 1);
    let layout = parse_save_layout(&in_cents).expect("the layout parses");
    let annotated = layout.match_file("demo.sav", 32).expect("the format fits").interpret(&bytes).expect("the save reads");
    let mut progress = parse_progress(CHECKLIST).expect("the checklist parses");
    progress.story = Some(crate::progress::story::parse_story(STORY, &progress).expect("the story parses"));
    progress.prices = Some(parse_prices(prices, &progress).expect("the prices parse"));
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

/// What the save says of a house: a few words, and all of it.
fn told(report: &ProgressReport, house: &str) -> (Option<String>, String)
{
    let standing = report.story.as_ref().and_then(|story| return story.of("houses", house)).expect("it is not done");
    return (standing.hint(), standing.in_words());
}

#[test]
fn an_item_says_what_it_costs_and_how_much_is_missing()
{
    let poor = report(PRICES, 30, 2099, false);
    assert_eq!(told(&poor, "hut"), (Some("$10 short".to_string()), "Can be done now. Costs: $40, and Ann has $30.".to_string()));
    let rich = report(PRICES, 30, 123_456, false);
    assert_eq!(told(&rich, "hut"), (None, "Can be done now. Costs: $40, and Bob has $1,234.".to_string()), "the richest buys it");
    let mortal = PRICES.replacen("field = \"counters.snapshots\"", "field = \"counters.snapshots\"\nonly_if = { field = \"flags.count\", equals = 0 }", 1);
    assert_eq!(told(&report(&mortal, 30, 123_456, false), "hut"), told(&rich, "hut"));
    assert_eq!(told(&report(&mortal, 30, 123_456, true), "hut").0.as_deref(), Some("$10 short"), "Bob is dead, and so is his money");
    assert_eq!(told(&rich, "villa").0.as_deref(), Some("$4,970 short"), "Bob cannot buy it");
    let in_debt = report(PRICES, -5, 0, false);
    assert_eq!(told(&in_debt, "hut").1, "Can be done now. Costs: $40, and Ann has $0.");
}

#[test]
fn the_price_stands_beside_what_is_missing_of_it()
{
    let line = |ann: i32| {
        let report = report(PRICES, ann, 0, false);
        let standing = report.story.as_ref().and_then(|story| return story.of("houses", "hut")).expect("it is not done");
        return (standing.hint(), standing.cost(), standing.is_affordable());
    };
    assert_eq!(line(30), (Some("$10 short".to_string()), Some("$40".to_string()), false));
    assert_eq!(line(50), (None, Some("$40".to_string()), true), "it can be paid, and still has a price");
}

#[test]
fn a_save_that_shows_a_mod_has_the_price_of_the_mod()
{
    assert_eq!(told(&report(PRICES, 0, 0, true), "villa").1, "Can be done now. Costs: $7,000, and Ann has $0.");
    assert_eq!(told(&report(PRICES, 0, 0, true), "hut").1, "Can be done now. Costs: $40, and Ann has $0.");
}

#[test]
fn money_that_waits_somewhere_counts_and_is_told_apart()
{
    let prices = "sign = \"$\"\n[[purse]]\nfield = \"progress.percent_complete\"\nstash = { field = \"counters.snapshots\", place = \"in the crib\" }\n\
        [[price]]\nitems = [\"houses/hut\"]\ncosts = 40\n";
    let poor = report(prices, 30, 500, false);
    assert_eq!(told(&poor, "hut"), (Some("$5 short".to_string()), "Can be done now. Costs: $40, and you have $35, $5 of it in the crib.".to_string()));
    let list = |report: &ProgressReport| return report.story.as_ref().and_then(|story| return story.shopping_list("houses")).map(|list| return list.in_words());
    assert_eq!(list(&poor).as_deref(), Some("the one still for sale costs $40, and you have $35, $5 of it in the crib"));
    assert_eq!(told(&report(prices, 30, 0, false), "hut").1, "Can be done now. Costs: $40, and you have $30.", "nothing waits there");
    assert_eq!(told(&report(prices, 30, 1000, false), "hut").0, None);
}

#[test]
fn a_category_says_what_the_rest_of_it_costs()
{
    let list = |prices: &str| return report(prices, 30, 0, false).story.and_then(|story| return story.shopping_list("houses")).map(|list| return list.in_words());
    assert_eq!(list(PRICES).as_deref(), Some("the 2 still for sale cost $5,040 in all"));
    let one_purse = "sign = \"$\"\n[[purse]]\nfield = \"progress.percent_complete\"\n[[price]]\nitems = [\"houses/hut\", \"houses/villa\"]\ncosts = 500\n";
    assert_eq!(list(one_purse).as_deref(), Some("the 2 still for sale cost $1,000 in all, and you have $30: not enough for any that can be bought now"));
}

#[test]
fn prices_that_cannot_be_are_refused_when_they_load()
{
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    let refused = |from: &str, to: &str| {
        let text = PRICES.replacen(from, to, 1);
        assert_ne!(text, PRICES);
        return parse_prices(&text, &progress).expect_err("the data is wrong").to_string();
    };
    assert!(refused("houses/hut", "houses/castle").contains("`houses/castle`"));
    assert!(refused("houses/hut", "houses/villa").contains("has two prices"));
    assert!(refused("costs = 40", "costs = 0").contains("above 0"));
    assert!(refused("name = \"Bob\"", "name = \"Ann\"").contains("a name of its own"));
    assert!(refused("name = \"Bob\"", "").contains("a name of its own"));
    assert!(refused("field = \"counters.snapshots\"", "field = \"\"").contains("needs a `field`"));
    assert!(refused("buyers = [\"Ann\"]", "buyers = [\"Eve\"]").contains("`Eve`"));
    let modded_first = format!("sign = \"$\"\n[[purse]]\nfield = \"flags.count\"\n[[price]]{}", PRICES.rsplit("[[price]]").next().expect("the last price").replace("buyers = [\"Ann\"]\n", ""));
    assert!(parse_prices(&modded_first, &progress).expect_err("no usual price").to_string().contains("before its usual one"));
    assert!(parse_prices("sign = \"$\"", &progress).expect_err("nothing in it").to_string().contains("no [[price]]"));
}
