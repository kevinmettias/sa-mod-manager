use super::*;
use crate::progress::{ItemMark, plan_marks, unmarkable_items};

const BY_HAND: &str = r#"
[[category]]
id = "packages"
name = "Hidden packages"
state = { by_hand = true }
mark = { never = "the save does not record the hidden packages, so they are marked by hand", by_hand = "note" }
item = [
    { id = "one", name = "$12,000, sunken wreck 1" },
    { id = "two", name = "$25,000, Altruist Camp 1" },
    { id = "three", name = "$11,000, sunken wreck 11" },
]
"#;

#[test]
fn a_by_hand_category_is_unknown_in_every_save_and_takes_the_users_own_marks()
{
    let layout = parse_progress(BY_HAND).expect("the checklist parses");
    let annotated = annotated_save();
    let report = evaluate_progress(&layout, &annotated, &ManualMarks::default());
    let packages = report.categories.first().expect("the category");
    assert_eq!((packages.done, packages.missing, packages.unknown, packages.total), (0, 0, 3, 3));
    assert_eq!(packages.unknown_reason, None, "items are unknown one by one and can be marked by hand");
    assert!(packages.missing_items.is_empty());
    let unknown: Vec<&str> = packages.unknown_items.iter().map(|item| return item.id.as_str()).collect();
    assert_eq!(unknown, ["one", "two", "three"]);
    assert_eq!(packages.item_states, vec![None, None, None]);

    let mut marks = ManualMarks::default();
    marks.mark("packages", "one", true);
    marks.mark("packages", "two", false);
    let marked = evaluate_progress(&layout, &annotated, &marks);
    let packages = marked.categories.first().expect("the category");
    assert_eq!((packages.done, packages.missing, packages.unknown), (1, 1, 1));
    assert_eq!(format!("{:.2}", packages.percent), "33.33");
    assert_eq!(packages.marked_by_hand, ["one", "two"]);
    assert!(marked.is_marked_by_hand("packages", "one"));
    assert!(marked.is_marked_by_hand("packages", "two"));
    assert!(!marked.is_marked_by_hand("packages", "three"));
}

#[test]
fn a_by_hand_item_cannot_be_written_into_the_save()
{
    let layout = parse_progress(BY_HAND).expect("the checklist parses");
    let annotated = annotated_save();
    let mark = ItemMark { category: "packages".to_string(), item: "one".to_string(), done: true };
    let refused = plan_marks(&layout, &annotated, std::slice::from_ref(&mark)).expect_err("the save does not record it").to_string();
    assert!(refused.contains("Hidden packages: $12,000, sunken wreck 1 cannot be marked"), "{refused}");
    assert!(refused.contains("the save does not record the hidden packages, so they are marked by hand"), "{refused}");
    let unmarkable = unmarkable_items(&layout, &annotated);
    for item in ["one", "two", "three"]
    {
        let reason = unmarkable.get(&("packages".to_string(), item.to_string())).expect("refused");
        assert!(reason.contains("the save does not record it"), "{item}: {reason}");
    }
}

#[test]
fn a_by_hand_state_is_whole_and_keeps_out_of_the_games_figure()
{
    let refused = |body: &str, reason: &str| {
        let text = format!("[[category]]\nid = \"c\"\nname = \"C\"\n{body}\n");
        let error = parse_progress(&text).expect_err("refused").to_string();
        assert!(error.contains(reason), "{body}: {error}");
    };
    let items = "item = [ { id = \"x\", name = \"X\" } ]";
    refused(&format!("state = {{ by_hand = false }}\n{items}"), "state `by_hand` is `true`");
    refused(&format!("state = {{ by_hand = true, field = \"f\" }}\n{items}"), "`by_hand` takes no other key");
    refused(&format!("state = {{ by_hand = true, count_field = \"f\" }}\n{items}"), "`by_hand` takes no other key");
    refused(
        "state = { by_hand = true }\nitem = [ { id = \"x\", name = \"X\", state = { field = \"f\" } } ]",
        "takes no item state",
    );
    refused(
        "state = { field = \"f\" }\nitem = [ { id = \"x\", name = \"X\", state = { by_hand = true } } ]",
        "`by_hand` belongs to the category's state",
    );
    refused(
        "counts_toward_game_percent = true\nstate = { by_hand = true }\nitem = [ { id = \"x\", name = \"X\" } ]",
        "cannot count toward or need the game's own figure",
    );
    refused(
        "needed_for_game_percent = true\nstate = { by_hand = true }\nitem = [ { id = \"x\", name = \"X\" } ]",
        "cannot count toward or need the game's own figure",
    );
    refused(
        "companion = \"side.dat\"\nstate = { by_hand = true }\nitem = [ { id = \"x\", name = \"X\" } ]",
        "takes a `by_hand` state or a `companion`",
    );
    // A category of the game with its own state still needs one per item.
    refused("item = [ { id = \"x\", name = \"X\" } ]", "has an item without a state");
}
