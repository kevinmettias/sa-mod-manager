//! What an edit of single fields takes along: the numbers that a save keeps
//! twice, the other fields of its items, and the totals that count them.

use crate::AnnotatedLayout;
use crate::progress::{ItemMark, LinkedEdits, ProgressLayout, SettledTotal, parse_progress, plan_marks, settled_totals, unmarkable_items};
use crate::save_layout::parse_save_layout;

const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 36 }
endian = "little"

[[format.array]]
path = "shown"
at = 0
count = 2
stride = 4
element = { type = "u32" }

[[format.array]]
path = "script"
at = 8
count = 2
stride = 4
element = { type = "u32" }

[[format.field]]
path = "met"
at = 16
type = "u8"

[[format.field]]
path = "rounds"
at = 17
type = "u8"

[[format.field]]
path = "rounds_shown"
at = 18
type = "u8"

[[format.field]]
path = "photos_taken"
at = 19
type = "u8"

[[format.field]]
path = "points"
at = 20
type = "f32"

[[format.array]]
path = "photos"
at = 24
count = 3
stride = 2
element = { fields = [ { path = "kind", at = 0, type = "u8" }, { path = "flags", at = 1, type = "u8" } ] }
"#;

const CHECKLIST: &str = r#"
[game_percent]
field = "points"

[[category]]
id = "friends"
name = "Friends"
item = [
  { id = "ann", name = "Ann", state = { field = "shown[0]", equals = 100 }, mark = { done = 100, undone = 99, needs = { field = "met", bit = 0, reason = "you have not met her yet" }, with = [ { field = "script[0]", same = true, min = 0, max = 100, otherwise = "she has left for good." } ] } },
  { id = "ben", name = "Ben", state = { field = "shown[1]", equals = 100 }, mark = { done = 100, undone = 99, needs = { field = "met", bit = 1, reason = "you have not met him yet" }, with = [ { field = "script[1]", same = true, min = 0, max = 100, otherwise = "he has left for good." } ] } },
]

[[category]]
id = "range"
name = "Range"
item = [
  { id = "pistol", name = "Pistol", state = { field = "rounds", at_least = 3 }, mark = { done = 3, undone = 2, with = [ { field = "rounds_shown", same = true } ] } },
  { id = "rifle", name = "Rifle", state = { field = "rounds", at_least = 6 }, mark = { done = 6, undone = 5, with = [ { field = "rounds_shown", same = true } ] } },
]

[[category]]
id = "photos"
name = "Photos"
counts_toward_game_percent = true
items = { count = 3, id_format = "photo-{n}" }
state = { array = "photos", field = "kind", equals = 0, verify_count = "photos_taken" }
mark = { undone = 20, with = [ { sibling = "flags", done = 9, undone = 0 } ] }
"#;

/// What -100 is without a sign.
const LEFT_FOR_GOOD: u32 = 4_294_967_196;

/// One save: Ann is at 40 and met, Ben is not met, four rounds are won, and the
/// first of three photos is taken.
#[derive(Clone)]
struct Save
{
    shown: [u32; 2],
    script: [u32; 2],
    met: u8,
    rounds: u8,
    rounds_shown: u8,
    photos_taken: u8,
    points: f32,
    kinds: [u8; 3],
}

impl Save
{
    fn new() -> Self
    {
        return Self {
            shown: [40, 0],
            script: [40, 0],
            met: 1,
            rounds: 4,
            rounds_shown: 4,
            photos_taken: 1,
            points: 1.0,
            kinds: [0, 20, 20],
        };
    }

    fn with(mut self, edit: impl FnOnce(&mut Self)) -> Self
    {
        edit(&mut self);
        return self;
    }

    fn interpret(&self) -> AnnotatedLayout
    {
        let mut bytes = Vec::new();
        for number in self.shown.iter().chain(&self.script)
        {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend([self.met, self.rounds, self.rounds_shown, self.photos_taken]);
        bytes.extend(self.points.to_le_bytes());
        for kind in self.kinds
        {
            bytes.extend([kind, if kind == 0 { 9 } else { 0 }]);
        }
        bytes.resize(36, 0);
        let layout = parse_save_layout(SAVE).expect("save layout parses");
        let format = layout.match_file("save.demo", 36).expect("format matches");
        return format.interpret(&bytes).expect("interpret save");
    }
}

fn checklist() -> ProgressLayout
{
    return parse_progress(CHECKLIST).expect("checklist parses");
}

/// What an edit of `before` takes along, as `path=value`, and what it does not.
fn taken_along(before: &Save, edit: impl FnOnce(&mut Save)) -> (Vec<String>, Vec<(String, String)>)
{
    let after = before.clone().with(edit);
    let LinkedEdits { writes, left, .. } = checklist().linked_writes(&before.interpret(), &after.interpret());
    return (writes.into_iter().map(|write| return format!("{}={}", write.path, write.value)).collect(), left);
}

fn only(write: &str) -> (Vec<String>, Vec<(String, String)>)
{
    return (vec![write.to_string()], Vec::new());
}

fn left(name: &str, reason: &str) -> (Vec<String>, Vec<(String, String)>)
{
    return (Vec::new(), vec![(name.to_string(), reason.to_string())]);
}

#[test]
fn a_number_that_is_kept_twice_follows_the_edit_of_either_place()
{
    let save = Save::new();
    assert_eq!(taken_along(&save, |save| save.shown[0] = 80), only("script[0]=80"));
    assert_eq!(taken_along(&save, |save| save.script[0] = 80), only("shown[0]=80"));
    assert_eq!(taken_along(&save, |save| save.rounds = 7), only("rounds_shown=7"));
    assert_eq!(taken_along(&save, |save| save.rounds_shown = 7), only("rounds=7"));
    let finished = Save::new().with(|save| (save.shown[0], save.script[0]) = (100, 100));
    assert_eq!(taken_along(&finished, |save| save.shown[0] = 50), only("script[0]=50"), "the value typed, and not one of the rule");
    let nothing = (Vec::new(), Vec::new());
    assert_eq!(taken_along(&save, |save| (save.shown[0], save.script[0]) = (80, 80)), nothing);
    let (writes, left) = taken_along(&save, |save| (save.shown[0], save.script[0]) = (80, 70));
    assert_eq!(writes, Vec::<String>::new(), "what was edited stays");
    assert!(left.iter().any(|(name, reason)| return name == "Friends: Ann" && reason.contains("different ones")), "{left:?}");
}

#[test]
fn a_number_that_stands_for_something_else_is_not_written_over()
{
    let gone = Save::new().with(|save| (save.shown[0], save.script[0]) = (LEFT_FOR_GOOD, LEFT_FOR_GOOD));
    assert_eq!(taken_along(&gone, |save| save.shown[0] = 80), left("Friends: Ann", "she has left for good"));
    let mark = |done: bool| return [ItemMark { category: "friends".to_string(), item: "ann".to_string(), done }];
    let refused = plan_marks(&checklist(), &gone.interpret(), &mark(true)).expect_err("she is gone").to_string();
    assert!(refused.contains("Friends: Ann cannot be marked: she has left for good"), "{refused}");
    // The save can have forgotten that they ever met.
    let forgotten = gone.with(|save| save.met = 0);
    let refused = unmarkable_items(&checklist(), &forgotten.interpret());
    let reason = refused.get(&("friends".to_string(), "ann".to_string())).map(String::as_str);
    assert_eq!(reason, Some("she has left for good"));
    let writes = plan_marks(&checklist(), &Save::new().interpret(), &mark(true)).expect("she is there");
    assert_eq!(writes.iter().map(|write| return write.path.as_str()).collect::<Vec<_>>(), ["script[0]", "shown[0]"]);
    assert!(writes.iter().all(|write| return write.value == "100"));
}

#[test]
fn a_number_goes_no_further_than_the_item_does()
{
    let save = Save::new();
    assert_eq!(taken_along(&save, |save| save.shown[0] = 150), left("Friends: Ann", "`shown[0]` goes from 0 to 100"));
    let other_number = left("Friends: Ann", "`script[0]` goes from 0 to 100, and any other number says: she has left for good");
    assert_eq!(taken_along(&save, |save| save.script[0] = LEFT_FOR_GOOD), other_number);
    assert_eq!(taken_along(&save, |save| save.script[0] = 150), other_number);
    assert_eq!(taken_along(&save, |save| save.shown[1] = 50), left("Friends: Ben", "you have not met him yet"));
}

#[test]
fn an_item_that_cannot_follow_leaves_the_others_theirs()
{
    let before = Save::new().interpret();
    let mut after = Save::new().with(|save| (save.shown, save.kinds) = ([100, 100], [0, 0, 20])).interpret();
    // The second photo is taken by its kind alone.
    let old = before.fields.iter().find(|field| return field.path == "photos[1].flags").expect("the flags").clone();
    let flags = after.fields.iter_mut().find(|field| return field.path == "photos[1].flags").expect("the flags");
    *flags = old;
    let linked = checklist().linked_writes(&before, &after);
    let writes: Vec<String> = linked.writes.iter().map(|write| return format!("{}={}", write.path, write.value)).collect();
    assert_eq!(writes, ["photos[1].flags=9", "script[0]=100"]);
    assert_eq!(linked.left, [("Friends: Ben".to_string(), "you have not met him yet".to_string())]);
}

#[test]
fn a_field_that_says_the_opposite_of_its_item_is_told_of()
{
    let set = |save: &mut AnnotatedLayout, path: &str, number: u8| {
        let field = save.fields.iter_mut().find(|field| return field.path == path).expect("a field of the save");
        (field.value, field.raw_bytes) = (number.into(), vec![number]);
    };
    let before = Save::new().interpret();
    // A preset took the photo, and it was put back by its kind alone.
    let mut after = before.clone();
    set(&mut after, "photos[1].flags", 9);
    let linked = checklist().linked_writes(&before, &after);
    assert_eq!(linked.writes, [], "what was edited stays");
    let [(item, reason)] = linked.at_odds.as_slice() else { panic!("one item: {:?}", linked.at_odds) };
    assert_eq!(item, "Photos: photo-2");
    assert!(reason.contains("it is not done, and `photos[1].flags`"), "{reason}");
    set(&mut after, "photos[1].kind", 0);
    assert_eq!(checklist().linked_writes(&before, &after).at_odds, [], "both say that it is taken");
}

/// The totals after an edit, each with what is written there and whether the
/// user is told of it.
fn totals(before: &Save, edit: impl FnOnce(&mut Save)) -> Vec<SettledTotal>
{
    let after = before.clone().with(edit);
    return settled_totals(&checklist(), &before.interpret(), &after.interpret());
}

fn written(totals: &[SettledTotal]) -> Vec<(&str, Option<&str>, bool)>
{
    return totals.iter().map(|total| return (total.path.as_str(), total.value.as_deref(), total.note.is_some())).collect();
}

#[test]
fn a_total_follows_the_items_whatever_was_typed_beside_them()
{
    let save = Save::new();
    let taken = totals(&save, |save| save.kinds[1] = 0);
    assert_eq!(written(&taken), [("photos_taken", Some("2"), false), ("points", Some("2"), false)]);
    // All of them were taken, and the total was typed when one was still to do.
    let short = totals(&save, |save| (save.kinds, save.photos_taken) = ([0, 0, 0], 2));
    assert_eq!(written(&short), [("photos_taken", Some("3"), true), ("points", Some("3"), false)]);
    let note = short.first().and_then(|total| return total.note.as_deref()).unwrap_or_default();
    assert!(note.contains("set to 3 and not to 2"), "{note}");
    // One was put back after the total was typed.
    let long = totals(&save, |save| (save.kinds, save.photos_taken) = ([0, 0, 20], 3));
    assert_eq!(written(&long), [("photos_taken", Some("2"), true), ("points", Some("2"), false)]);
    let right = totals(&save, |save| (save.kinds, save.photos_taken, save.points) = ([0, 0, 0], 3, 3.0));
    assert_eq!(written(&right), []);
}

#[test]
fn a_total_that_was_wrong_before_is_never_below_its_items()
{
    let short = Save::new().with(|save| (save.kinds, save.photos_taken, save.points) = ([0, 0, 0], 2, 2.0));
    let back = totals(&short, |save| save.kinds = [20, 20, 20]);
    assert_eq!(written(&back), [("photos_taken", Some("0"), false), ("points", Some("0"), false)]);
    let shorter = Save::new().with(|save| (save.kinds, save.photos_taken) = ([0, 0, 20], 1));
    let all = totals(&shorter, |save| save.kinds = [0, 0, 0]);
    assert_eq!(written(&all).first(), Some(&("photos_taken", Some("3"), false)));
}

#[test]
fn a_total_that_was_edited_alone_stays_and_is_told_of()
{
    let typed = totals(&Save::new(), |save| save.photos_taken = 3);
    assert_eq!(written(&typed), [("photos_taken", None, true)]);
    let note = typed.first().and_then(|total| return total.note.as_deref()).unwrap_or_default();
    assert!(note.contains("it is 3 now, and 1 of them are done"), "{note}");
    // Put right by hand.
    let wrong = Save::new().with(|save| save.photos_taken = 2);
    assert_eq!(written(&totals(&wrong, |save| save.photos_taken = 1)), []);
    assert_eq!(written(&totals(&wrong, |save| save.rounds = 5)), [], "nothing of its items was edited");
}
