//! Marking items done or not done: what is written, and what is refused.

mod edited_fields;

use super::*;
use crate::AnnotatedLayout;
use crate::progress::{ItemMark, check_marks, marks_of_category, plan_marks, settled_totals, unmarkable_items};

const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 48 }
endian = "little"

[[format.field]]
path = "points"
at = 0
type = "f32"

[[format.field]]
path = "jumps_done"
at = 4
type = "u8"

[[format.field]]
path = "flags"
at = 5
type = "u8"
edit = { min = 0, max = 255 }

[[format.field]]
path = "locked"
at = 6
type = "u8"

[[format.field]]
path = "reward"
at = 7
type = "u8"

[[format.field]]
path = "list.count"
at = 8
type = "u8"

[[format.field]]
path = "level"
at = 9
type = "u8"
edit = { max = 5 }

[[format.field]]
path = "level_mask"
at = 10
type = "u8"

[[format.field]]
path = "jobs_flag"
at = 11
type = "u8"

[[format.field]]
path = "friends"
at = 22
type = "u8"
edit = { min = 0, max = 255 }

[[format.field]]
path = "friends_met"
at = 23
type = "u8"

[[format.field]]
path = "ann"
at = 30
type = "u8"

[[format.field]]
path = "ben"
at = 31
type = "u8"

[[format.array]]
path = "list.used"
at = 12
count = { field = "list.count" }
stride = 1
element = { type = "u8" }

[[format.array]]
path = "list.slots"
at = 12
count = 4
stride = 1
element = { type = "u8" }

[[format.array]]
path = "jumps"
at = 16
count = 3
stride = 2
element = { fields = [ { path = "done", at = 0, type = "bool8", edit = { min = 0, max = 1 } }, { path = "found", at = 1, type = "bool8" } ] }

[[format.array]]
path = "records"
at = 24
count = 3
stride = 2
element = { fields = [ { path = "id", at = 0, type = "u8" }, { path = "owner", at = 1, type = "u8", edit = { min = 0, max = 255 } } ] }

[[format.array]]
path = "handles"
at = 32
count = 2
stride = 4
element = { type = "u32" }

[[format.array]]
path = "pickup"
at = 40
count = 2
stride = 4
element = { fields = [ { path = "kind", at = 0, type = "u8", edit = { min = 0, max = 255 } }, { path = "generation", at = 2, type = "u16" } ] }
"#;

const CHECKLIST: &str = r#"
[game_percent]
field = "points"

[[category]]
id = "jumps"
name = "Jumps"
counts_toward_game_percent = true
items = { count = 3, id_format = "jump-{n}" }
state = { array = "jumps", field = "done", verify_count = "jumps_done" }
mark = { with = [ { sibling = "found", done = 1 }, { field = "reward", all = true, add = 10 } ] }

[[category]]
id = "flags"
name = "Flags"
item = [
  { id = "low", name = "Low", state = { field = "flags", bit = 0 } },
  { id = "high", name = "High", state = { field = "flags", bit = 3 }, mark = { needs = { field = "level", at_least = 2, reason = "level 2 comes first" } } },
  { id = "locked", name = "Locked", state = { field = "locked" } },
  { id = "never", name = "Never", state = { field = "flags", bit = 4 }, mark = { never = "the game decides it" } },
  { id = "kept", name = "Kept", state = { field = "flags", bit = 5 }, mark = { never_undone = "nothing is left to bring back" } },
]

[[category]]
id = "levels"
name = "Levels"
item = [
  { id = "1", name = "Level 1", state = { field = "level", at_least = 1 }, mark = { with = [ { field = "level_mask", done = 1, undone = 0 } ] } },
  { id = "2", name = "Level 2", state = { field = "level", at_least = 2 }, mark = { with = [ { field = "level_mask", done = 3, undone = 1 } ] } },
  { id = "3", name = "Level 3", state = { field = "level", at_least = 3 }, mark = { with = [ { field = "level_mask", done = 7, undone = 3 } ] } },
]

[[category]]
id = "discs"
name = "Discs"
mark = { list = { slots = "list.slots", count = "list.count" } }
item = [
  { id = "a", name = "A", state = { array = "list.used", contains = 21 } },
  { id = "b", name = "B", state = { array = "list.used", contains = 22 } },
  { id = "c", name = "C", state = { array = "list.used", contains = 23 } },
]

[[category]]
id = "hoods"
name = "Hoods"
state = { array = "records", where = { field = "id", first = 7 }, field = "owner", equals = 0 }
mark = { undone = 2 }
items = { count = 4, id_format = "hood-{n}" }

[[category]]
id = "won"
name = "Won"
item = [
  { id = "8", name = "Eight", state = { field = "records[0].owner", exceeds = ["level"] }, mark = { with = [ { sibling = "owner", done = 5 } ] } },
  { id = "9", name = "Nine", state = { field = "records[2].owner", exceeds = ["level"] }, mark = { with = [ { sibling = "owner", done = 5 } ] } },
]

[[category]]
id = "photos"
name = "Photos"
items = { count = 2, id_format = "photo-{n}" }
state = { handles = "handles", into = "pickup", generation = "generation", removed = { field = "kind", equals = 0 } }
mark = { undone = 3 }

[[category]]
id = "wars"
name = "Wars"
items = { count = 5, id_format = "war-{n}" }
state = { count_field = "level", in_order = true }
mark = { with = [ { field = "reward", add = 2 }, { field = "jobs_flag", all = true, done = 1, undone = 0 } ] }

[[category]]
id = "friends"
name = "Friends"
item = [
  { id = "ann-1", name = "Ann 1", state = { field = "friends", bit = 0 }, mark = { with = [ { field = "friends_met", all = true, add = 1 }, { field = "ann", all = true, done = 1, undone = 0 } ] } },
  { id = "ann-2", name = "Ann 2", state = { field = "friends", bit = 1 }, mark = { with = [ { field = "friends_met", all = true, add = 1 }, { field = "ann", all = true, done = 1, undone = 0 } ] } },
  { id = "ben-1", name = "Ben 1", state = { field = "friends", bit = 2 }, mark = { with = [ { field = "friends_met", all = true, add = 1 }, { field = "ben", all = true, done = 1, undone = 0 } ] } },
]

[[category]]
id = "beside"
name = "Beside"
companion = "profile.dat"
items = { count = 1, id_format = "beside-{n}" }
state = { field = "flags" }
"#;

fn save_bytes() -> Vec<u8>
{
    let mut bytes = vec![0u8; 48];
    for (at, value) in [
        // One point, one jump done and found.
        (2, 128), (3, 63), (4, 1), (16, 1), (17, 1),
        // Level 1, and the discs B and A.
        (9, 1), (10, 1), (8, 2), (12, 22), (13, 21),
        // Hoods 7 to 9: ours, theirs, theirs.
        (24, 7), (26, 8), (27, 2), (28, 9), (29, 2),
        // Two photos: the first is there, the place of the second is reused.
        (34, 5), (36, 1), (38, 6), (40, 3), (42, 5), (44, 3), (46, 9),
    ]
    {
        if let Some(byte) = bytes.get_mut(at)
        {
            *byte = value;
        }
    }
    return bytes;
}

fn interpret(bytes: &[u8]) -> AnnotatedLayout
{
    let layout = parse_save_layout(SAVE).expect("save layout parses");
    let format = layout.match_file("save.demo", 48).expect("format matches");
    return format.interpret(bytes).expect("interpret save");
}

fn mark(item: &str, done: bool) -> ItemMark
{
    let (category, item) = item.split_once(':').expect("category:item");
    return ItemMark { category: category.to_string(), item: item.to_string(), done };
}

/// What marking writes, as `path=value`.
fn written(marks: &[ItemMark]) -> Result<Vec<String>, String>
{
    let progress = parse_progress(CHECKLIST).expect("checklist parses");
    let writes = plan_marks(&progress, &interpret(&save_bytes()), marks).map_err(|error| return error.to_string())?;
    return Ok(writes.into_iter().map(|write| return format!("{}={}", write.path, write.value)).collect());
}

fn refusal(item: &str, done: bool) -> String
{
    return written(&[mark(item, done)]).expect_err("the mark is refused");
}

#[test]
fn an_item_is_marked_with_the_fields_the_game_writes_along()
{
    assert_eq!(written(&[mark("jumps:jump-2", true)]), Ok(vec!["jumps[1].done=true".into(), "jumps[1].found=true".into()]));
    // Only what is done is taken back: the jump stays found.
    assert_eq!(written(&[mark("jumps:jump-1", false)]), Ok(vec!["jumps[0].done=false".into()]));
    // It is done already.
    assert_eq!(written(&[mark("jumps:jump-1", true)]), Ok(Vec::new()));
}

#[test]
fn the_last_item_of_a_group_writes_what_belongs_to_the_group()
{
    let both = written(&[mark("jumps:jump-3", true), mark("jumps:jump-2", true)]).expect("both are marked");
    assert!(both.contains(&"reward=10".to_string()), "{both:?}");
}

#[test]
fn two_groups_that_share_a_total_each_move_it()
{
    let ann = [mark("friends:ann-1", true), mark("friends:ann-2", true)];
    assert_eq!(written(&ann), Ok(vec!["ann=1".into(), "friends=3".into(), "friends_met=1".into()]));
    assert_eq!(written(&ann[..1]), Ok(vec!["friends=1".into()]));
    let everyone = [ann.as_slice(), &[mark("friends:ben-1", true)]].concat();
    assert_eq!(written(&everyone), Ok(vec!["ann=1".into(), "ben=1".into(), "friends=7".into(), "friends_met=2".into()]));
}

#[test]
fn an_edited_field_takes_along_what_belongs_to_its_items()
{
    let progress = parse_progress(CHECKLIST).expect("checklist parses");
    let (friends, friends_met) = (22, 23);
    let linked = |edits: &[(usize, u8)]| -> Vec<String> {
        let mut bytes = save_bytes();
        for (at, value) in edits
        {
            *bytes.get_mut(*at).expect("inside the save") = *value;
        }
        let linked = progress.linked_writes(&interpret(&save_bytes()), &interpret(&bytes));
        assert_eq!(linked.left, [], "the edit fits");
        return linked.writes.into_iter().map(|write| return format!("{}={}", write.path, write.value)).collect();
    };
    assert_eq!(linked(&[(friends, 3)]), ["ann=1", "friends_met=1"]);
    assert_eq!(linked(&[(friends, 3), (friends_met, 9)]), ["ann=1"], "what was edited itself stays");
    assert!(linked(&[(friends, 1)]).is_empty(), "nothing belongs to the first alone");
}

#[test]
fn items_that_share_a_field_do_not_undo_each_other()
{
    assert_eq!(written(&[mark("flags:low", true), mark("flags:kept", true)]), Ok(vec!["flags=33".into()]));
    let up = written(&[mark("levels:3", true), mark("levels:2", true)]).expect("levels are marked");
    assert_eq!(up, ["level=3", "level_mask=7"]);
    let down = written(&[mark("levels:1", false)]).expect("the level is taken back");
    assert_eq!(down, ["level=0", "level_mask=0"]);
}

#[test]
fn a_count_takes_its_other_counters_along()
{
    assert_eq!(written(&[mark("wars:war-3", true)]), Ok(vec!["level=3".into(), "reward=4".into()]));
    let all = written(&[mark("wars:war-5", true)]).expect("the last war is marked");
    assert_eq!(all, ["jobs_flag=1", "level=5", "reward=8"]);
    // What the reward gave is used up already.
    assert_eq!(written(&[mark("wars:war-1", false)]), Ok(vec!["level=0".into()]));
}

#[test]
fn a_whole_category_is_marked_as_far_as_it_can_be()
{
    let progress = parse_progress(CHECKLIST).expect("checklist parses");
    let annotated = interpret(&save_bytes());
    let ids = |category: &str, done: bool| {
        let found = marks_of_category(&progress, &annotated, category, done).expect("the category is known");
        return found.marks.into_iter().map(|mark| return mark.item).collect::<Vec<_>>();
    };
    let left = |category: &str, done: bool| {
        let found = marks_of_category(&progress, &annotated, category, done).expect("the category is known");
        return found.left.into_iter().map(|(mark, reason)| return (mark.item, reason)).collect::<Vec<_>>();
    };
    assert_eq!(ids("jumps", true), ["jump-2", "jump-3"]);
    assert_eq!(ids("flags", true), ["low", "kept"]);
    assert_eq!(ids("discs", false), ["a", "b"]);
    let flags = left("flags", true);
    assert_eq!(flags.iter().map(|(item, _)| return item.as_str()).collect::<Vec<_>>(), ["high", "locked", "never"]);
    assert_eq!(flags.last().map(|(_, reason)| return reason.as_str()), Some("the game decides it"));
    // What is as wanted already is not left out: there is nothing to do.
    assert_eq!(left("discs", true), []);
    assert!(marks_of_category(&progress, &annotated, "nothing", true).is_err());
}

#[test]
fn a_list_grows_at_its_end_and_closes_its_gaps()
{
    assert_eq!(written(&[mark("discs:c", true)]), Ok(vec!["list.count=3".into(), "list.slots[2]=23".into()]));
    let gone = written(&[mark("discs:b", false)]).expect("the disc is taken out");
    assert_eq!(gone, ["list.count=1", "list.slots[0]=21", "list.slots[1]=0"]);
    let swapped = written(&[mark("discs:b", false), mark("discs:c", true)]).expect("one for the other");
    assert_eq!(swapped, ["list.slots[0]=21", "list.slots[1]=23"]);
}

#[test]
fn a_record_is_found_by_its_value_and_a_stored_handle_by_its_element()
{
    assert_eq!(written(&[mark("hoods:hood-2", true)]), Ok(vec!["records[1].owner=0".into()]));
    assert_eq!(written(&[mark("hoods:hood-1", false)]), Ok(vec!["records[0].owner=2".into()]));
    assert_eq!(written(&[mark("photos:photo-1", true)]), Ok(vec!["pickup[0].kind=0".into()]));
    assert_eq!(written(&[mark("won:8", true)]), Ok(vec!["records[0].owner=5".into()]));
    let refused = refusal("won:9", false);
    assert!(refused.contains("cannot be taken back: ") && refused.contains("does not say how"), "{refused}");
    assert!(refusal("photos:photo-2", false).contains("something else"));
    assert!(refusal("hoods:hood-4", true).contains("no record"));
}

#[test]
fn an_item_the_save_cannot_take_is_refused_with_the_reason()
{
    assert!(refusal("flags:never", true).contains("cannot be marked: the game decides it"));
    assert!(refusal("flags:locked", true).contains("not edited"));
    assert!(refusal("flags:high", true).contains("level 2 comes first"));
    assert!(refusal("beside:beside-1", true).contains("profile.dat"));
    assert!(refusal("flags:nothing", true).contains("no item"));
    let kept = [mark("flags:kept", true), mark("flags:kept", false)];
    assert!(written(&kept).is_ok(), "nothing was done before, so nothing is taken back");
}

const FRIEND_SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 2 }
endian = "little"
field = [
  { path = "met", at = 0, type = "u8" },
  { path = "liking", at = 1, type = "u8", confidence = "verified", edit = { max = 100, when = { field = "met", equals = 1 } } },
]
"#;

/// The friendship with somebody the player has yet to meet is not done, and no mark
/// makes it so, whether the mark says what it writes or the state does.
#[test]
fn an_item_whose_field_is_closed_in_this_save_is_missing_and_takes_no_mark()
{
    let layout = parse_save_layout(FRIEND_SAVE).expect("save layout parses");
    let format = layout.match_file("save.demo", 2).expect("format matches");
    let save = |met: u8| return format.interpret(&[met, 50]).expect("interpret save");
    for marking in ["", "mark = { done = 75, undone = 74 }"]
    {
        let text = format!(
            "[[category]]\nid = \"friends\"\nname = \"Friends\"\n{marking}\nitem = [{{ id = \"ann\", name = \"Ann\", state = {{ field = \"liking\", at_least = 75 }} }}]\n"
        );
        let progress = parse_progress(&text).expect("checklist parses");
        let marks = [mark("friends:ann", true)];

        let report = evaluate_progress(&progress, &save(0), &ManualMarks::default());
        let left: Vec<(usize, usize)> = report.categories.iter().map(|category| return (category.missing, category.unknown)).collect();
        assert_eq!(left, [(1, 0)]);
        let refused = plan_marks(&progress, &save(0), &marks).expect_err("they have not met");
        assert!(refused.to_string().contains("does not take it yet"), "{refused}");
        assert_eq!(plan_marks(&progress, &save(1), &marks).expect("they have met").len(), 1);
    }
}

#[test]
fn the_items_that_cannot_be_marked_are_known_beforehand()
{
    let progress = parse_progress(CHECKLIST).expect("checklist parses");
    let refused = unmarkable_items(&progress, &interpret(&save_bytes()));
    let ids: Vec<String> = refused.keys().map(|(category, item)| return format!("{category}:{item}")).collect();
    assert_eq!(
        ids,
        ["beside:beside-1", "flags:high", "flags:locked", "flags:never", "hoods:hood-4", "photos:photo-2", "won:9"]
    );
}

#[test]
fn the_edited_save_has_to_say_what_was_asked()
{
    let progress = parse_progress(CHECKLIST).expect("checklist parses");
    let before = interpret(&save_bytes());
    let mut edited = save_bytes();
    for (at, value) in [(9usize, 3u8), (18, 1)]
    {
        if let Some(byte) = edited.get_mut(at)
        {
            *byte = value;
        }
    }
    let after = interpret(&edited);
    let totals = settled_totals(&progress, &before, &after);
    let totals: Vec<(&str, Option<&str>)> =
        totals.iter().map(|total| return (total.path.as_str(), total.value.as_deref())).collect();
    assert_eq!(totals, [("jumps_done", Some("2")), ("points", Some("2"))]);
    // Without the totals the save contradicts itself.
    assert!(check_marks(&progress, &before, &after, &[mark("levels:3", true)]).is_err());
    if let Some(totals) = edited.get_mut(2..5)
    {
        totals.copy_from_slice(&[0, 64, 2]);
    }
    let after = interpret(&edited);
    let outcome = check_marks(&progress, &before, &after, &[mark("levels:3", true)]).expect("it reads as asked");
    // What else reads the level, or was given it, goes along.
    let followed: Vec<(&str, bool)> = outcome.followed.iter().map(|(name, done)| return (name.as_str(), *done)).collect();
    assert_eq!(
        followed,
        [
            ("Jumps: jump-2", true),
            ("Levels: Level 2", true),
            ("Won: Nine", false),
            ("Wars: war-2", true),
            ("Wars: war-3", true),
        ]
    );
    assert!(check_marks(&progress, &before, &after, &[mark("discs:c", true)]).is_err());
}

#[test]
fn a_mark_that_does_not_fit_its_state_is_refused_when_the_data_loads()
{
    let wrong = |state: &str, mark: &str| {
        let text = format!(
            "[[category]]\nid = \"x\"\nname = \"X\"\nitems = {{ count = 1, id_format = \"x-{{}}\" }}\nstate = {state}\nmark = {mark}\n"
        );
        return parse_progress(&text).is_err();
    };
    assert!(wrong("{ field = \"a\" }", "{}"));
    assert!(wrong("{ field = \"a\" }", "{ list = { slots = \"s\", count = \"c\" } }"));
    assert!(wrong("{ field = \"a\" }", "{ with = [ { sibling = \"b\", done = 1 } ] }"));
    assert!(wrong("{ field = \"a\" }", "{ never = \"no\", done = 1 }"));
    assert!(wrong("{ field = \"a\" }", "{ with = [ { field = \"b\" } ] }"));
    assert!(wrong("{ field = \"a\" }", "{ with = [ { field = \"b\", add = 1, done = 1 } ] }"));
    assert!(!wrong("{ field = \"a[2].b\" }", "{ with = [ { sibling = \"c\", done = 1 } ] }"));
    assert!(!wrong("{ field = \"a\", at_least = 2 }", "{ with = [ { field = \"b\", same = true } ] }"));
    assert!(wrong("{ field = \"a\", bit = 2 }", "{ with = [ { field = \"b\", same = true } ] }"));
    assert!(wrong("{ array = \"a\", contains = 2 }", "{ with = [ { field = \"b\", same = true } ] }"));
    assert!(wrong("{ field = \"a\" }", "{ with = [ { field = \"b\", same = true, done = 1 } ] }"));
    assert!(wrong("{ field = \"a\" }", "{ with = [ { field = \"b\", same = true, all = true } ] }"));
    let range = |rest: &str| return wrong("{ field = \"a\" }", &format!("{{ with = [ {{ field = \"b\", {rest} }} ] }}"));
    assert!(!range("same = true, min = 0, max = 9, otherwise = \"it is gone\""));
    assert!(range("same = true, min = 0, max = 9"));
    assert!(range("same = true, min = 9, max = 0, otherwise = \"it is gone\""));
    assert!(range("done = 1, min = 0, max = 9, otherwise = \"it is gone\""));
}
