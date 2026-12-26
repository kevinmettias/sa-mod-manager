//! Which record of a save each checklist item is in, and what it is called.

use super::searched_elements::searched_save;
use super::*;

const NAMED_PROGRESS: &str = r#"
[[category]]
id = "levels"
name = "Jobs"
item = [
    { id = "job-1", name = "Docks job: level 1", state = { array = "record", where = { field = "hash", equals = 77 }, field = "level", at_least = 1 } },
    { id = "job-2", name = "Docks job: level 2", state = { array = "record", where = { field = "hash", equals = 77 }, field = "level", at_least = 2 } },
    { id = "twice", name = "Recorded twice", state = { array = "record", where = { field = "hash", equals = 5 }, field = "level" } },
]

[[category]]
id = "finds"
name = "Finds"
item = [
    { id = "first", name = "First", state = { array = "found", contains = 12 } },
    { id = "not-found", name = "Not found", state = { array = "found", contains = 13 } },
]

[[category]]
id = "single"
name = "Single"
item = [ { id = "one", name = "One", state = { field = "record[1].hash", bit = 0 } } ]
"#;

fn label_at(items: &ItemFields, path: &str) -> Option<String>
{
    return items_label(items.at(path));
}

#[test]
fn a_record_goes_by_the_name_of_the_items_it_holds()
{
    let progress = parse_progress(NAMED_PROGRESS).expect("progress parses");
    let items = ItemFields::read(&progress, &searched_save(&[9, 12]));

    let job = Some("Jobs: Docks job".to_string());
    assert_eq!(label_at(&items, "record[2].level"), job, "every field of the record is named");
    assert_eq!(label_at(&items, "record[2].hash"), job);
    assert_eq!(label_at(&items, "record[0].level"), None, "two records hold the value, so neither is the item");
    assert_eq!(label_at(&items, "found[1]"), Some("Finds: First".to_string()));
    assert_eq!(label_at(&items, "found[0]"), None);
    assert_eq!(label_at(&items, "record[1].hash"), Some("Single: One".to_string()));
    assert_eq!(label_at(&items, "record[1].level"), Some("Single: One".to_string()), "the rest of the record");
    assert_eq!(label_at(&items, "found_count"), None);
}

#[test]
fn items_without_a_common_name_are_listed_up_to_a_few()
{
    let item = |name: &str| return FieldItem {
        category_id: "tags".to_string(),
        category: "Tags".to_string(),
        id: name.to_string(),
        name: name.to_string(),
    };
    let named: Vec<FieldItem> = ["Alpha", "Beta", "Gamma", "Delta", "Echo"].into_iter().map(item).collect();
    assert_eq!(items_label(&named).as_deref(), Some("Tags: Alpha, Beta, Gamma and 2 more"));
    assert_eq!(items_label(named.get(..2).expect("two items")).as_deref(), Some("Tags: Alpha, Beta"));
    assert_eq!(items_label(&[]), None);
}
