//! Items found by a value an array element holds, and what the save's own count
//! and records say about those it does not name.

use super::*;

const SEARCHED_LAYOUT: &str = r#"
[[format]]
id = "searched"
match = { size = 64 }
endian = "little"

[[format.field]]
path = "found_count"
at = 0
type = "u32"

[[format.array]]
path = "record"
at = 4
count = 4
stride = 8
element = { fields = [ { path = "hash", at = 0, type = "u32" }, { path = "level", at = 4, type = "u32" } ] }

[[format.array]]
path = "found"
at = 36
count = { field = "found_count" }
stride = 4
element = { type = "u32" }
"#;

const SEARCHED_PROGRESS: &str = r#"
[[category]]
id = "jobs"
name = "Jobs"
item = [
    { id = "finished", name = "Finished", state = { array = "record", where = { field = "hash", equals = 4000000001 }, field = "level", at_least = 2 } },
    { id = "started", name = "Started", state = { array = "record", where = { field = "hash", equals = 77 }, field = "level", at_least = 2 } },
    { id = "unrecorded", name = "Unrecorded", state = { array = "record", where = { field = "hash", equals = 78 }, field = "level", at_least = 2 } },
    { id = "repeated", name = "Recorded twice", state = { array = "record", where = { field = "hash", equals = 5 }, field = "level", at_least = 2 } },
]

[[category]]
id = "finds"
name = "Finds"
state = { verify_count = "found_count" }
item = [
    { id = "first", name = "First", state = { array = "found", contains = 2589008247 } },
    { id = "second", name = "Second", state = { array = "found", contains = 12 } },
    { id = "third", name = "Third", state = { array = "found", contains = 13 } },
]

[[category]]
id = "elsewhere"
name = "Not in this save"
item = [
    { id = "record", name = "Record", state = { array = "nowhere", where = { field = "hash", equals = 5 }, field = "level" } },
    { id = "subfield", name = "Subfield", state = { array = "record", where = { field = "nothing", equals = 5 }, field = "level" } },
    { id = "id", name = "Id", state = { array = "nowhere", contains = 5 } },
]
"#;

fn searched_report(found: &[u32]) -> ProgressReport
{
    return searched_report_of(SEARCHED_PROGRESS, found);
}

fn searched_report_of(progress: &str, found: &[u32]) -> ProgressReport
{
    let annotated = searched_save(found);
    let progress = parse_progress(progress).expect("searched progress parses");
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

/// A save with the records 5 (twice), 4000000001 at level 3 and 77 at level 1.
pub(super) fn searched_save(found: &[u32]) -> AnnotatedLayout
{
    let count = u32::try_from(found.len()).expect("count fits u32");
    let mut words = vec![count, 5, 2, 4_000_000_001, 3, 77, 1, 5, 2];
    words.extend_from_slice(found);
    let mut bytes: Vec<u8> = words.iter().flat_map(|word| return word.to_le_bytes()).collect();
    bytes.resize(64, 0);
    let layout = parse_save_layout(SEARCHED_LAYOUT).expect("searched layout parses");
    let save_format = layout.match_file("save.searched", 64).expect("format matches");
    return save_format.interpret(&bytes).expect("interpret");
}

#[test]
fn progress_finds_an_element_by_the_value_it_holds()
{
    let report = searched_report(&[12, 2_589_008_247]);
    assert_eq!(
        category_named(&report, "jobs").item_states,
        vec![Some(true), Some(false), None, None],
        "no element, or two with the same value, leaves the item unknown"
    );
    let finds = category_named(&report, "finds");
    assert_eq!(finds.item_states, vec![Some(true), Some(true), Some(false)]);
    assert_eq!(finds.count, Some(2));
    assert_eq!(
        category_named(&searched_report(&[]), "finds").item_states,
        vec![Some(false); 3],
        "an array read as empty holds none of the items"
    );
    assert_eq!(category_named(&report, "elsewhere").item_states, vec![None, None, None]);
}

/// Two jobs with a record, one of them done, and two the save lost.
const COUNTED_PROGRESS: &str = r#"
[[category]]
id = "jobs"
name = "Jobs"
state = { verify_count = "found_count" }
item = [
    { id = "finished", name = "Finished", state = { array = "record", where = { field = "hash", equals = 4000000001 }, field = "level", at_least = 2 } },
    { id = "started", name = "Started", state = { array = "record", where = { field = "hash", equals = 77 }, field = "level", at_least = 2 } },
    { id = "lost", name = "Lost", state = { array = "record", where = { field = "hash", equals = 78 }, field = "level", at_least = 2 } },
    { id = "lost-too", name = "Lost too", state = { array = "record", where = { field = "hash", equals = 79 }, field = "level", at_least = 2 } },
]
"#;

#[test]
fn progress_settles_unknown_items_when_the_saves_own_count_leaves_one_reading()
{
    let jobs = |count: usize| {
        let report = searched_report_of(COUNTED_PROGRESS, &vec![1; count]);
        return category_named(&report, "jobs").clone();
    };
    let none_left = jobs(1);
    assert_eq!(none_left.item_states, vec![Some(true), Some(false), Some(false), Some(false)]);
    assert_eq!((none_left.done, none_left.missing, none_left.unknown), (1, 3, 0));
    let all_lost_done = jobs(3);
    assert_eq!(all_lost_done.item_states, vec![Some(true), Some(false), Some(true), Some(true)]);
    assert_eq!(all_lost_done.unknown_reason, None);
    let one_of_two = jobs(2);
    assert_eq!(one_of_two.item_states, vec![Some(true), Some(false), None, None]);
    assert_eq!(
        one_of_two.unknown_reason.as_deref(),
        Some("the save counts 2 done, but names only 1 of them")
    );
    let too_few = jobs(0);
    assert_eq!(too_few.item_states, vec![None; 4], "a count below the done items refutes the states");
    assert_eq!((too_few.done, too_few.missing, too_few.unknown), (0, 0, 4));
}

const OPTIONAL_PROGRESS: &str = r#"
[[category]]
id = "jobs"
name = "Jobs"
item = [
    { id = "finished", name = "Finished", state = { array = "record", where = { field = "hash", equals = 4000000001 }, field = "level", at_least = 2 }, optional = true },
    { id = "added", name = "Added", state = { array = "record", where = { field = "hash", equals = 78 }, field = "level", at_least = 2 }, optional = true },
    { id = "started", name = "Started", state = { array = "record", where = { field = "hash", equals = 77 }, field = "level", at_least = 2 } },
]

[[category]]
id = "elsewhere"
name = "Not in this save"
item = [
    { id = "record", name = "Record", state = { array = "nowhere", where = { field = "hash", equals = 5 }, field = "level" }, optional = true },
]
"#;

#[test]
fn progress_leaves_out_an_optional_item_the_save_has_no_record_of()
{
    let report = searched_report_of(OPTIONAL_PROGRESS, &[]);
    let jobs = category_named(&report, "jobs");
    assert_eq!((jobs.done, jobs.missing, jobs.unknown, jobs.total), (1, 1, 0, 2));
    assert_eq!(format!("{:.2}", jobs.percent), "50.00");
    let left_out: Vec<&str> = jobs.left_out_items.iter().map(|item| return item.id.as_str()).collect();
    assert_eq!(left_out, vec!["added"]);
    assert_eq!(
        jobs.item_states,
        vec![Some(true), None, Some(false)],
        "states keep the place of the declared items"
    );
    let elsewhere = category_named(&report, "elsewhere");
    assert_eq!(
        (elsewhere.unknown, elsewhere.total),
        (1, 1),
        "a save without the whole array does not show that the item does not exist"
    );
}

#[test]
fn progress_reads_an_item_as_done_once_its_element_is_gone()
{
    let tracked = |first: i64, level: i64| {
        let text = format!(
            "[[category]]\nid = \"c\"\nname = \"C\"\nitems = {{ count = 3, id_format = \"{{}}\" }}\nstate = {{ array = \"record\", where = {{ field = \"hash\", first = {first} }}, field = \"level\", equals = {level}, gone = true }}\n"
        );
        return category_named(&searched_report_of(&text, &[]), "c").item_states.clone();
    };
    assert_eq!(tracked(76, 1), vec![Some(true), Some(false), Some(true)], "77 is still there");
    assert_eq!(tracked(76, 2), vec![Some(true); 3], "number 77 now belongs to something else");
    assert_eq!(tracked(4, 2), vec![Some(true), None, Some(true)], "two records hold number 5");
}

#[test]
fn progress_reads_an_item_as_done_once_any_of_its_records_is()
{
    let state_of = |values: &str, level: i64| {
        let text = format!(
            "[[category]]\nid = \"c\"\nname = \"C\"\nitem = [ {{ id = \"x\", name = \"X\", state = {{ array = \"record\", where = {{ field = \"hash\", any = [{values}] }}, field = \"level\", equals = {level} }} }} ]\n"
        );
        return category_named(&searched_report_of(&text, &[]), "c").item_states.first().copied().flatten();
    };
    assert_eq!(state_of("77, 4000000001", 3), Some(true), "either of two records decides");
    assert_eq!(state_of("5", 2), Some(true), "two records may hold the same value");
    assert_eq!(state_of("77, 5", 3), Some(false));
    assert_eq!(state_of("78", 1), Some(false), "a value the save has not written yet is still to do");
}

/// The finds and the four records are two arrays that belong together: the
/// place of a find is the place of its record.
#[test]
fn progress_finds_a_place_by_the_value_a_second_array_holds()
{
    let text = r#"
[[category]]
id = "c"
name = "C"
item = [
    { id = "third", name = "Third", state = { array = "record", where = { array = "found", any = [30] }, field = "level", at_least = 1 } },
    { id = "second", name = "Second", state = { array = "found", where = { array = "record", field = "hash", equals = 4000000001 }, equals = 20 } },
    { id = "absent", name = "Absent", state = { array = "record", where = { array = "found", any = [40] }, field = "level" } },
    { id = "unread", name = "Unread", state = { array = "record", where = { array = "nowhere", any = [30] }, field = "level" } },
]
"#;
    let report = searched_report_of(text, &[10, 20, 30]);
    assert_eq!(
        category_named(&report, "c").item_states,
        vec![Some(true), Some(true), Some(false), None]
    );
}

#[test]
fn progress_names_the_items_done_when_the_save_has_their_order()
{
    let layout = SEARCHED_LAYOUT.replace("path = \"found\"\nat = 36\ncount = { field = \"found_count\" }", "path = \"order\"\nat = 36\ncount = 4");
    let jobs = |state: &str, order: [u32; 4], done: u32| {
        let text = format!("[[category]]\nid = \"c\"\nname = \"C\"\nitems = {{ count = 4, id_format = \"{{}}\" }}\nstate = {{ {state} }}\n");
        let words: Vec<u32> = [vec![done], vec![0; 8], order.to_vec()].concat();
        let mut bytes: Vec<u8> = words.iter().flat_map(|word| return word.to_le_bytes()).collect();
        bytes.resize(64, 0);
        let layout = parse_save_layout(&layout).expect("the layout");
        let read = layout.match_file("save.searched", 64).expect("it matches").interpret(&bytes).expect("the save");
        let progress = parse_progress(&text).expect("the checklist");
        return category_named(&evaluate_progress(&progress, &read, &ManualMarks::default()), "c").clone();
    };
    let ordered = "count_field = \"found_count\", order = { array = \"order\", first = 1 }";
    let two = jobs(ordered, [3, 1, 4, 2], 2);
    assert_eq!(two.item_states, vec![Some(true), Some(false), Some(true), Some(false)]);
    assert_eq!((two.done, two.missing, two.unknown), (2, 2, 0));
    let spoiled = jobs(ordered, [3, 3, 4, 2], 2);
    assert_eq!(spoiled.item_states, vec![None; 4], "an order that names a job twice is none");
    assert_eq!((spoiled.done, spoiled.missing), (2, 2), "how many are done is still known");
    assert_eq!(jobs(ordered, [0; 4], 4).item_states, vec![Some(true); 4], "with all of them done no order is needed");
}

#[test]
fn progress_counts_numbered_items_off_in_order_when_the_data_says_so()
{
    let deliveries = |state: &str| {
        let text = format!(
            "[[category]]\nid = \"c\"\nname = \"C\"\nitems = {{ count = 4, id_format = \"{{}}\" }}\nstate = {{ {state} }}\n"
        );
        return category_named(&searched_report_of(&text, &[1, 1]), "c").clone();
    };
    let in_order = deliveries("count_field = \"found_count\", in_order = true");
    assert_eq!(in_order.item_states, vec![Some(true), Some(true), Some(false), Some(false)]);
    assert_eq!((in_order.done, in_order.missing, in_order.unknown), (2, 2, 0));
    assert_eq!(in_order.unknown_reason, None);
    let any_order = deliveries("count_field = \"found_count\"");
    assert_eq!(any_order.item_states, vec![None; 4]);
    assert_eq!((any_order.done, any_order.missing, any_order.unknown), (2, 2, 0));
    let unread = deliveries("count_field = \"no_such_field\", in_order = true");
    assert_eq!((unread.done, unread.missing, unread.unknown), (0, 0, 4), "no count at all tells nothing");
}
