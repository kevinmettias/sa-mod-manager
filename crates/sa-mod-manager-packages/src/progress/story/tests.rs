use super::*;
use super::super::report::CategoryProgress;
use super::super::schema::{ProgressLayout, parse_progress};

const CHECKLIST: &str = r#"
[[category]]
id = "missions"
name = "Missions"
state = { array = "missions" }
item = [
    { id = "first", name = "First" },
    { id = "second", name = "Second" },
    { id = "bridge", name = "The Bridge" },
    { id = "third", name = "Third" },
    { id = "last", name = "The Last One" },
]

[[category]]
id = "dates"
name = "Dates"
state = { array = "dates" }
item = [{ id = "ann", name = "Ann" }, { id = "bea", name = "Bea" }]

[[category]]
id = "tags"
name = "Tags"
items = { count = 4, id_format = "tag-{}" }
state = { array = "tags" }
"#;

const STORY: &str = r#"
[[story_part]]
id = "island"
name = "The island"
items = ["missions/first", "missions/second", "missions/bridge"]

[[story_part]]
id = "mainland"
name = "The mainland"
items = ["missions/third", "missions/last"]

[[story_event]]
id = "bea-gone"
name = "Bea is gone"
decided_in = ["missions/third"]
state = { field = "bea_gone", equals = 1 }

[[available]]
items = ["missions/first", "tags/*"]

[[available]]
items = ["missions/second"]
after = ["missions/first"]

[[available]]
items = ["missions/bridge"]
after = ["missions/second"]

[[available]]
items = ["missions/third"]
after = ["missions/bridge"]

[[available]]
items = ["missions/last"]
after = ["missions/third", { of = ["tags/*"], done = 2 }]

[[available]]
items = ["dates/ann"]
after = ["missions/first"]
until = ["missions/bridge"]
note = "She moves away."

[[available]]
items = ["dates/bea"]
after = ["missions/second"]
until = ["event/bea-gone"]
"#;

fn checklist() -> ProgressLayout
{
    return parse_progress(CHECKLIST).expect("the sample checklist parses");
}

fn refused(story: &str) -> String
{
    return parse_story(story, &checklist()).expect_err("the story is refused").to_string();
}

/// The standing of a save in which exactly `done` is done.
fn standing_of(story: &str, done: &[&str], bea_gone: Option<bool>) -> StoryStanding
{
    let progress = checklist();
    let story = parse_story(story, &progress).expect("the sample story parses");
    let events = story.events.iter().map(|event| return (event.key.clone(), bea_gone)).collect();
    return standing_in(&progress, &story, done, &events);
}

fn standing_in(progress: &ProgressLayout, story: &Story, done: &[&str], events: &EventStates) -> StoryStanding
{
    let categories: Vec<CategoryProgress> = progress
        .categories
        .iter()
        .map(|category| {
            let states: Vec<Option<bool>> =
                category.items.iter().map(|item| return Some(done.contains(&item_key(&category.id, &item.id).as_str()))).collect();
            return with_states(category, states);
        })
        .collect();
    return StoryStanding::new(story, progress, &categories, events, &BTreeMap::new());
}

fn with_states(category: &super::super::schema::ProgressCategory, states: Vec<Option<bool>>) -> CategoryProgress
{
    let done = states.iter().filter(|state| return **state == Some(true)).count();
    let pick = |wanted: Option<bool>| {
        return category.items.iter().zip(&states).filter(|(_, state)| return **state == wanted).map(|(item, _)| return item.clone()).collect::<Vec<_>>();
    };
    let missing_items = pick(Some(false));
    return CategoryProgress {
        id: category.id.clone(),
        name: category.name.clone(),
        done,
        missing: missing_items.len(),
        unknown: 0,
        total: category.items.len(),
        percent: 0.0,
        count: None,
        unknown_reason: None,
        not_counted: None,
        missing_items,
        unknown_items: pick(None),
        left_out_items: Vec::new(),
        marked_by_hand: Vec::new(),
        item_states: states,
    };
}

fn names(items: &[StoryItem]) -> Vec<String>
{
    return items.iter().map(|item| return item.name.clone()).collect();
}

fn words(standing: &StoryStanding, key: &str) -> String
{
    let (category, item) = key.split_once('/').expect("a key has a category");
    return standing.of(category, item).map_or("done".to_string(), ItemStanding::in_words);
}

/// What an item that can be done now ends with, for good.
fn ends_with<'s>(standing: &'s StoryStanding, key: &str) -> Option<&'s str>
{
    let (category, item) = key.split_once('/').expect("a key has a category");
    return standing.of(category, item)?.availability.ending().map(|ending| return ending.name.as_str());
}

#[test]
fn a_new_game_shows_what_is_open_and_what_comes_later()
{
    let standing = standing_of(STORY, &[], Some(false));

    assert_eq!(words(&standing, "missions/first"), "Can be done now.");
    assert_eq!(words(&standing, "missions/bridge"), "Opens after “Second”, 2 missions away.");
    assert_eq!(words(&standing, "dates/ann"), "Opens after “First”, and ends with “The Bridge”. She moves away.");
    assert_eq!(words(&standing, "missions/last"), "Opens after “Third” and 2 of “tag-0”, “tag-1”, “tag-2” and “tag-3”, 4 missions and 2 other things away.");
    let deadlines = standing.deadlines();
    let opening: Vec<_> = deadlines.iter().map(|end| return (end.items.len(), names(&end.opening))).collect();
    assert_eq!(opening, [(0, vec!["Ann".to_string()]), (0, vec!["Bea".to_string()])], "nothing that is open ends");
    let parts: Vec<_> = standing.parts.iter().map(|part| return (part.state, part.done, part.total, names(&part.next))).collect();
    assert_eq!(
        parts,
        [(PartState::Current, 0, 3, vec!["First".to_string()]), (PartState::Later, 0, 2, Vec::new())]
    );
}

#[test]
fn what_ends_soonest_comes_first()
{
    let standing = standing_of(STORY, &["missions/first", "missions/second"], Some(false));

    assert_eq!(words(&standing, "dates/ann"), "Can be done now, but only until “The Bridge”, which can be done now. She moves away.");
    assert_eq!(
        words(&standing, "dates/bea"),
        "Can be done now, but only until “Bea is gone”, decided in “Third”, 1 mission away."
    );
    let deadlines = standing.deadlines();
    let ends: Vec<_> = deadlines.iter().map(|end| return (end.ending.name.as_str(), end.ending.urgency(), names(&end.items))).collect();
    assert_eq!(
        ends,
        [
            ("The Bridge", Urgency::Next, vec!["Ann".to_string()]),
            ("Bea is gone", Urgency::Near, vec!["Bea".to_string()]),
        ]
    );
}

#[test]
fn what_has_ended_is_missed_and_a_choice_that_fell_the_other_way_ends_nothing()
{
    let done = ["missions/first", "missions/second", "missions/bridge", "missions/third"];

    let kept = standing_of(STORY, &done, Some(false));
    assert_eq!(words(&kept, "dates/ann"), "Can no longer be done: it ended with “The Bridge”. She moves away.");
    assert_eq!(words(&kept, "dates/bea"), "Can be done now.");
    let left = standing_of(STORY, &done, Some(true));
    assert_eq!(words(&left, "dates/bea"), "Can no longer be done: it ended with “Bea is gone”.");
    let unsaid = standing_of(STORY, &done, None);
    assert_eq!(words(&unsaid, "dates/bea"), "The save does not say whether it can be done now.");
}

#[test]
fn an_item_that_its_own_ending_needs_has_no_deadline()
{
    let story = STORY.replace("items = [\"missions/second\"]\nafter = [\"missions/first\"]", "items = [\"missions/second\"]\nafter = [\"missions/first\"]\nuntil = [\"missions/last\"]");
    assert_ne!(story, STORY);
    let standing = standing_of(&story, &["missions/first"], Some(false));

    assert_eq!(words(&standing, "missions/second"), "Can be done now.");
}

#[test]
fn what_needs_something_missed_is_missed_too()
{
    let story = format!("{STORY}\n[[available]]\nitems = [\"tags/tag-0\"]\nafter = [\"dates/ann\"]\n");
    let story = story.replace("items = [\"missions/first\", \"tags/*\"]", "items = [\"missions/first\", \"tags/tag-1\", \"tags/tag-2\", \"tags/tag-3\"]");
    let standing = standing_of(&story, &["missions/first", "missions/second", "missions/bridge"], Some(false));

    assert_eq!(words(&standing, "tags/tag-0"), "Can no longer be done: it needs “Ann”, which is missed.");
}

#[test]
fn a_second_time_to_do_something_is_named()
{
    let story = format!("{STORY}\n[[available]]\nitems = [\"dates/ann\"]\nafter = [\"missions/last\"]\n");
    let before = standing_of(&story, &["missions/first", "missions/second"], Some(false));
    assert_eq!(
        words(&before, "dates/ann"),
        "Can be done now until “The Bridge”, which can be done now, and again after “The Last One”. She moves away."
    );
    assert!(before.deadlines().iter().all(|end| return end.ending.name != "The Bridge"), "a pause loses nothing");
    let pauses = before.pauses();
    let told: Vec<_> = pauses.iter().map(|pause| return (pause.ending.pause_in_words(), names(&pause.items))).collect();
    let bridge = "“The Bridge”, which can be done now, until “The Last One”".to_string();
    assert_eq!(told, [(bridge, vec!["Ann".to_string()])]);
    assert_eq!(before.of("dates", "ann").and_then(ItemStanding::hint).as_deref(), Some("pauses with “The Bridge”"));
    assert_eq!(before.of("dates", "ann").and_then(ItemStanding::hint_to_the_end).as_deref(), Some("pauses with “The Bridge”"));
    assert_eq!(ends_with(&before, "dates/ann"), None, "it can be done again for as long as one likes");
    let between = standing_of(&story, &["missions/first", "missions/second", "missions/bridge"], Some(false));
    assert_eq!(words(&between, "dates/ann"), "Opens after “The Last One”, 2 missions and 2 other things away.");
}

#[test]
fn what_may_happen_at_any_time_is_told_and_not_urgent()
{
    let story = STORY.replace("decided_in = [\"missions/third\"]\n", "");
    assert_ne!(story, STORY);
    let standing = standing_of(&story, &["missions/first", "missions/second"], Some(false));

    assert_eq!(words(&standing, "dates/bea"), "Can be done now, but only until “Bea is gone”, which can happen at any time.");
    let deadlines = standing.deadlines();
    let order: Vec<_> = deadlines.iter().map(|end| return (end.ending.name.as_str(), end.ending.urgency())).collect();
    assert_eq!(order, [("The Bridge", Urgency::Next), ("Bea is gone", Urgency::Far)]);
}

#[test]
fn what_was_done_before_it_could_be_shows_a_mistake_in_the_package()
{
    let standing = standing_of(STORY, &["missions/first", "missions/bridge", "dates/bea"], Some(false));
    assert_eq!(names(&standing.done_too_early), ["Bea", "The Bridge"]);
    // Ann was met before the bridge closed that.
    let standing = standing_of(STORY, &["missions/first", "missions/second", "missions/bridge", "dates/ann"], Some(false));
    assert!(standing.done_too_early.is_empty());
}

#[test]
fn items_can_open_one_after_the_other()
{
    let story = STORY.replace("items = [\"missions/first\", \"tags/*\"]", "items = [\"missions/first\"]");
    let story = format!("{story}\n[[available]]\nitems = [\"tags/*\"]\nafter = [\"missions/first\"]\nin_order = true\n");
    let standing = standing_of(&story, &["missions/first", "tags/tag-0"], Some(false));

    assert_eq!(words(&standing, "tags/tag-1"), "Can be done now.");
    assert_eq!(words(&standing, "tags/tag-3"), "Opens after “tag-2”, 2 other things away.");
}

#[test]
fn what_opened_since_an_earlier_save_is_named()
{
    let earlier = standing_of(STORY, &["missions/first"], Some(false));
    let later = standing_of(STORY, &["missions/first", "missions/second"], Some(false));

    assert_eq!(names(&later.opened_since(&earlier)), ["Bea", "The Bridge"]);
    assert_eq!(later.opens_in("dates", "bea"), Some(0));
    assert_eq!(later.opens_in("missions", "last"), Some(1));
}

#[test]
fn a_category_that_is_only_counted_still_opens_things()
{
    let progress = checklist();
    let story = parse_story(STORY, &progress).expect("the sample story parses");
    let done = ["missions/first", "missions/second", "missions/bridge", "missions/third"];
    let standing = |tags_done: usize| {
        let categories: Vec<CategoryProgress> = progress
            .categories
            .iter()
            .map(|category| {
                if category.id != "tags"
                {
                    let states = category.items.iter().map(|item| return Some(done.contains(&item_key(&category.id, &item.id).as_str())));
                    return with_states(category, states.collect());
                }
                let mut counted = with_states(category, vec![None; 4]);
                counted.done = tags_done;
                counted.missing = 4usize.saturating_sub(tags_done);
                return counted;
            })
            .collect();
        return StoryStanding::new(&story, &progress, &categories, &story.events.iter().map(|event| return (event.key.clone(), Some(false))).collect(), &BTreeMap::new());
    };

    assert_eq!(words(&standing(1), "missions/last"), "Opens after 2 of 4 in “Tags”.");
    assert_eq!(words(&standing(2), "missions/last"), "Can be done now.");
}

#[test]
fn a_story_with_a_mistake_is_refused_with_its_name()
{
    for (table, reason) in [
        ("[[available]]\nitems = [\"missions/fourth\"]", "`missions/fourth` names no item"),
        ("[[available]]\nitems = [\"dates/*\"]\nuntil = [\"event/war\"]", "`event/war` names no item"),
        ("[[available]]\nitems = [\"dates/*\"]\nafter = [{ of = [\"tags/*\"], done = 5 }]", "5 of 4 items"),
        ("[[available]]\nitems = [\"dates/*\"]\nbefore = [\"missions/last\"]", "unknown field `before`"),
        ("[[story_part]]\nid = \"island\"\nname = \"Again\"\nitems = []", "`island` needs an id of its own"),
        ("[[story_event]]\nid = \"war\"\nname = \"War\"\nstate = {}", "event `war`"),
    ]
    {
        let error = refused(&format!("{STORY}\n{table}\n"));
        assert!(error.contains(reason), "{error}");
        assert!(error.contains("story.toml"), "{error}");
    }
    assert!(refused("").contains("[[available]]"));
}

/// The sample story with other rules for the two dates and the tags.
fn with_rules(rules: &str) -> String
{
    let (missions, _) = STORY.split_once("[[available]]\nitems = [\"dates/ann\"]").expect("the rules of the dates");
    return format!("{missions}{rules}").replace("[\"missions/first\", \"tags/*\"]", "[\"missions/first\"]");
}

#[test]
fn a_pause_after_which_everything_is_over_is_an_ending()
{
    // Ann is there again after the third mission, unless Bea has left in it.
    let story = with_rules(
        r#"
[[available]]
items = ["dates/ann"]
until = ["missions/bridge", "event/bea-gone"]

[[available]]
items = ["dates/ann"]
after = ["missions/third"]
until = ["event/bea-gone"]

[[available]]
items = ["dates/bea", "tags/*"]
"#,
    );
    let start = standing_of(&story, &[], Some(false));
    assert_eq!(
        words(&start, "dates/ann"),
        "Can be done now until “The Bridge”, 2 missions away, and again after “Third” until “Bea is gone”."
    );
    let deadlines = start.deadlines();
    let told: Vec<_> = deadlines.iter().map(|end| return (end.ending.name.as_str(), end.items.len(), names(&end.again))).collect();
    assert_eq!(told, [("Bea is gone", 0, vec!["Ann".to_string()])], "the loss behind the pause is told");
    assert_eq!(ends_with(&start, "dates/ann"), Some("Bea is gone"), "and the item itself has the same end");
    assert_eq!(start.of("dates", "ann").and_then(ItemStanding::hint).as_deref(), Some("pauses with “The Bridge”"), "what comes soon is told first");
    let whole = start.of("dates", "ann").and_then(ItemStanding::hint_to_the_end);
    assert_eq!(whole.as_deref(), Some("pauses with “The Bridge”, ends with “Bea is gone”"));
    assert!(deadlines.iter().all(|end| return end.opening.is_empty()), "what can be done now is not told as opening later");
    assert_eq!(start.pauses().len(), 1);

    let after = story.replace("after = [\"missions/third\"]\nuntil", "after = [\"missions/third\", \"dates/bea\"]\nuntil");
    let after = after.replace("items = [\"dates/bea\", \"tags/*\"]\n", "items = [\"tags/*\"]\n\n[[available]]\nitems = [\"dates/bea\"]\nuntil = [\"missions/bridge\"]\n");
    let lost = standing_of(&after, &[], Some(false));
    assert_eq!(words(&lost, "dates/ann"), "Can be done now, but only until “The Bridge”, 2 missions away.", "nothing opens it again without Bea");
}

#[test]
fn a_pause_that_is_far_off_gives_way_to_the_loss_behind_it()
{
    let story = with_rules(
        r#"
[[available]]
items = ["dates/ann"]
until = ["missions/last"]

[[available]]
items = ["dates/ann"]
after = ["missions/last"]
until = ["event/bea-gone"]

[[available]]
items = ["dates/bea", "tags/*"]
"#,
    );
    let story = story.replace("decided_in = [\"missions/third\"]\n", "");
    let hint = |story: &str| return standing_of(story, &[], Some(false)).of("dates", "ann").and_then(ItemStanding::hint);
    assert_eq!(hint(&story).as_deref(), Some("until “Bea is gone”"));
    let whole = standing_of(&story, &[], Some(false)).of("dates", "ann").and_then(ItemStanding::hint_to_the_end);
    assert_eq!(whole.as_deref(), Some("until “Bea is gone”"), "it is not told twice");

    let kept = story.replace("after = [\"missions/last\"]\nuntil = [\"event/bea-gone\"]", "after = [\"missions/last\"]");
    assert_ne!(kept, story);
    assert_eq!(hint(&kept), None, "nothing is lost, and it is long until the pause");
}

#[test]
fn what_the_story_takes_back_is_done_in_vain_until_then()
{
    let story = STORY.replace("note = \"She moves away.\"", "taken_back = true");
    assert_ne!(story, STORY);
    let is_in_vain = |story: &str, done: &[&str]| return standing_of(story, done, None).of("dates", "ann").is_some_and(ItemStanding::is_in_vain);
    assert!(is_in_vain(&story, &["missions/first"]));
    assert!(!is_in_vain(STORY, &["missions/first"]), "an ending alone takes nothing back");
    assert!(!is_in_vain(&story, &["missions/first", "missions/second", "missions/bridge"]), "afterwards it counts, or is missed");
    let endless = story.replace("until = [\"missions/bridge\"]\ntaken_back", "taken_back");
    assert!(endless != story && refused(&endless).contains("no `until` says by what"), "{}", refused(&endless));
}

#[test]
fn what_opens_only_after_a_choice_is_not_told_as_open_before_it()
{
    let story = with_rules("\n[[available]]\nitems = [\"dates/*\", \"tags/*\"]\nafter = [\"missions/third\"]\nuntil = [\"event/bea-gone\"]\n");
    let start = standing_of(&story, &[], Some(false));
    assert_eq!(words(&start, "dates/ann"), "Opens after “Third”, 4 missions away, but never if “Bea is gone”.");
    let deadlines = start.deadlines();
    let end = deadlines.first().expect("the choice");
    assert_eq!((end.items.len(), end.opening.len(), end.never.len()), (0, 0, 6));
}

#[test]
fn a_few_choices_are_named()
{
    let any = |done: usize| {
        let rules = format!("\n[[available]]\nitems = [\"dates/ann\"]\nafter = [{{ of = [\"tags/*\"], done = {done} }}]\n\n[[available]]\nitems = [\"dates/bea\", \"tags/*\"]\n");
        return words(&standing_of(&with_rules(&rules), &[], Some(false)), "dates/ann");
    };
    assert_eq!(any(1), "Opens after one of “tag-0”, “tag-1”, “tag-2” and “tag-3”.");
    assert_eq!(any(4), "Opens after “tag-0”, “tag-1”, “tag-2” and “tag-3”.");
}

#[test]
fn rules_in_a_circle_leave_every_way_out_open()
{
    let story = with_rules(
        r#"
[[available]]
items = ["dates/ann"]
after_any = ["dates/bea", "missions/first"]

[[available]]
items = ["dates/bea"]
after = ["dates/ann"]

[[available]]
items = ["tags/*"]
after = ["dates/bea"]
"#,
    );
    let start = standing_of(&story, &[], Some(false));
    assert_eq!(words(&start, "dates/ann"), "Opens after “Bea” or “First”.");
    assert_eq!(words(&start, "tags/tag-0"), "Opens after “Bea”, 1 mission and 2 other things away.");
    assert!(start.missed().is_empty());
}

#[test]
fn an_open_time_counts_though_the_save_does_not_tell_another()
{
    let story = with_rules("\n[[available]]\nitems = [\"dates/*\", \"tags/*\"]\nafter = [\"event/bea-gone\"]\n\n[[available]]\nitems = [\"dates/ann\"]\n");
    let start = standing_of(&story, &[], None);
    assert_eq!(words(&start, "dates/ann"), "Can be done now.");
    assert_eq!(words(&start, "dates/bea"), "The save does not say whether it can be done now.");
}

#[test]
fn a_mission_that_ends_something_is_told_before_what_may_happen_at_any_time()
{
    let story = with_rules("\n[[available]]\nitems = [\"dates/*\", \"tags/*\"]\nuntil = [\"event/bea-gone\", \"missions/first\"]\n");
    let story = story.replace("decided_in = [\"missions/third\"]\n", "");
    let start = standing_of(&story, &[], Some(false));
    assert_eq!(words(&start, "dates/ann"), "Can be done now, but only until “First”, which can be done now.");
}

#[test]
fn a_choice_is_decided_in_the_mission_that_comes_first()
{
    let story = STORY.replace("decided_in = [\"missions/third\"]", "decided_in = [\"missions/third\", \"missions/second\"]");
    let start = standing_of(&story.replace("items = [\"dates/bea\"]\nafter = [\"missions/second\"]", "items = [\"dates/bea\"]"), &[], Some(false));
    assert_eq!(words(&start, "dates/bea"), "Can be done now, but only until “Bea is gone”, decided in “Second”, 1 mission away.");
}

#[test]
fn what_the_checklist_leaves_out_is_not_counted_as_done()
{
    let rules = "\n[[available]]\nitems = [\"dates/*\"]\nafter = [{ of = [\"tags/*\"], done = 3 }]\n\n[[available]]\nitems = [\"tags/*\"]\n";
    let progress = checklist();
    let story = parse_story(&with_rules(rules), &progress).expect("the story parses");
    let mut categories: Vec<CategoryProgress> =
        progress.categories.iter().map(|category| return with_states(category, vec![Some(false); category.items.len()])).collect();
    let tags = categories.last_mut().expect("the tags");
    tags.left_out_items = tags.missing_items.drain(..2).collect();
    tags.missing = 2;
    let events = story.events.iter().map(|event| return (event.key.clone(), Some(false))).collect();
    let standing = StoryStanding::new(&story, &progress, &categories, &events, &BTreeMap::new());
    assert_eq!(words(&standing, "dates/ann"), "Opens after “tag-2” and “tag-3”.", "two are left, so two are asked for");
}

#[test]
fn a_story_that_waits_names_the_mission_that_opens_next()
{
    let story = STORY.replace("after = [\"missions/first\"]\n\n[[available]]\nitems = [\"missions/bridge\"]", "after = [\"missions/first\", \"dates/ann\"]\n\n[[available]]\nitems = [\"missions/bridge\"]");
    let playing = standing_of(&story, &[], Some(false));
    assert_eq!(playing.next_mission, None);
    let waiting = standing_of(&story, &["missions/first"], Some(false));
    assert!(waiting.parts.iter().all(|part| return part.state == PartState::Later));
    assert_eq!(waiting.next_mission.map(|mission| return mission.name).as_deref(), Some("Second"));
    let told = standing_of(&story, &["missions/first", "missions/second", "missions/bridge", "missions/third", "missions/last"], Some(false));
    assert_eq!(told.next_mission, None);
}

/// Do everything a save offers, all that is no mission first and then one
/// mission after another. When it offers nothing, the next event happens: a
/// level is reached by playing and is no item. Returns what is left after that.
fn left_after_playing(progress: &ProgressLayout, story: &Story) -> Vec<String>
{
    let missions: std::collections::BTreeSet<&String> = story.parts.iter().flat_map(|part| return &part.items).collect();
    let mut events: EventStates = story.events.iter().map(|event| return (event.key.clone(), Some(false))).collect();
    let mut to_happen = story.events.iter().map(|event| return event.key.clone());
    let mut done = std::collections::BTreeSet::new();
    loop
    {
        let categories: Vec<CategoryProgress> = progress
            .categories
            .iter()
            .map(|category| {
                let is_done = |item: &super::super::ProgressItem| return Some(done.contains(&item_key(&category.id, &item.id)));
                return with_states(category, category.items.iter().map(is_done).collect());
            })
            .collect();
        let standing = StoryStanding::new(story, progress, &categories, &events, &BTreeMap::new());
        assert_eq!(names(&standing.done_too_early), Vec::<String>::new());
        let open: Vec<String> = standing
            .items()
            .filter(|(_, item)| return matches!(item.availability, Availability::Now { .. }))
            .map(|(key, _)| return key.to_string())
            .collect();
        let (next, beside): (Vec<String>, Vec<String>) = open.into_iter().partition(|key| return missions.contains(key));
        if beside.is_empty() && next.is_empty()
        {
            let left: Vec<String> = standing.items().map(|(key, item)| return format!("{key}: {:?}", item.availability)).collect();
            match to_happen.next().filter(|_| return !left.is_empty())
            {
                Some(event) => events.insert(event, Some(true)),
                None => return left,
            };
            continue;
        }
        done.extend(if beside.is_empty() { next.into_iter().take(1).collect() } else { beside });
    }
}

fn shipped_packages() -> crate::package_store::PackageSet
{
    return crate::package_store::load_packages(&crate::package_store::PackageRoots {
        configured: Vec::new(),
        installed: std::path::PathBuf::from("no-such-folder"),
        bundled: crate::test_support::repository_root().join("packages"),
    })
    .expect("load the bundled packages");
}

/// Whether each of these items is open in a save of a shipped package in which
/// exactly `done` is done and, of the events, only `happened`.
fn shipped_states<'s, const ITEMS: usize>(package: &str, done: &[&str], happened: &str, items: [&'s str; ITEMS]) -> [(&'s str, &'static str); ITEMS]
{
    let set = shipped_packages();
    let record = set.records().iter().find(|record| return record.id == package).expect("the package is shipped");
    let progress = super::super::read_progress(record, &set.codecs_of(package), std::path::Path::new("no-such-game"));
    let progress = progress.expect("the checklist reads").expect("the package has a checklist");
    let story = progress.story.as_ref().expect("the package tells a story");
    let events = story.events.iter().map(|event| return (event.key.clone(), Some(event.key == happened))).collect();
    let standing = standing_in(&progress, story, done, &events);
    return items.map(|key| {
        let (category, item) = key.split_once('/').expect("a key has a category");
        let found = standing.of(category, item).unwrap_or_else(|| panic!("{key} is no item that is left"));
        return (key, match &found.availability
        {
            Availability::Now { .. } => "now",
            Availability::Later(_) => "later",
            Availability::Missed { .. } => "missed",
            Availability::Unsaid => "unsaid",
        });
    });
}

#[test]
fn what_only_one_character_does_waits_while_they_cannot_be_played()
{
    let missions = [
        "missions/m_arm1", "missions/m_arm3", "missions/m_trv1", "missions/m_trv3", "missions/m_mic1", "missions/m_mic2",
        "missions/sc_fin_k_choice",
    ];
    let states = |played: usize, happened: &str| {
        let items = ["skills/michael-stamina", "optional-strangers/sc_rc_eps1", "skills/franklin-stamina", "skills/trevor-stamina"];
        let done: Vec<&str> = missions.into_iter().take(played).collect();
        return shipped_states(ADAPTER_V, &done, happened, items).map(|(_, state)| return state);
    };
    assert_eq!(states(2, ""), ["now", "now", "now", "later"], "nobody has met Trevor");
    assert_eq!(states(3, ""), ["later", "later", "later", "now"], "after Mr. Philips only Trevor can be played");
    assert_eq!(states(4, ""), ["now"; 4], "after Friends Reunited");
    assert_eq!(states(5, ""), ["later", "later", "now", "now"], "after Bury the Hatchet Michael is a prisoner");
    assert_eq!(states(6, ""), ["now"; 4], "after Fresh Meat");
    assert_eq!(states(7, "event/michael-gone"), ["missed", "missed", "now", "now"]);
    assert_eq!(states(7, "event/trevor-gone"), ["now", "now", "now", "missed"]);
}

#[test]
fn friends_are_away_only_once_both_of_their_last_missions_are_done()
{
    let (someone, diamonds) = ("story_missions/mission-14", "story_missions/mission-72");
    let states = |last: &[&str]| {
        let before = [34, 42, 60, 71].map(|mission| return format!("story_missions/mission-{mission}"));
        let done: Vec<&str> = before.iter().map(String::as_str).chain(last.iter().copied()).collect();
        let items = ["friend_activities/friend-jacob-pool", "friend_abilities/ability-brucie", "races/race-elevated", "friend_activities/friend-packie-pool"];
        return shipped_states(ADAPTER_IV, &done, "", items).map(|(_, state)| return state);
    };
    assert_eq!(states(&[]), ["now", "now", "now", "later"], "Packie waits for Diamonds are a Girl's Best Friend");
    assert_eq!(states(&[someone]), ["now", "now", "now", "later"]);
    assert_eq!(states(&[diamonds]), ["now"; 4]);
    assert_eq!(states(&[someone, diamonds]), ["later"; 4]);
    assert_eq!(states(&[someone, diamonds, "story_missions/mission-91"]), ["later"; 4]);
    assert_eq!(states(&[someone, diamonds, "story_missions/mission-91", "story_missions/mission-50094"]), ["now"; 4]);
}

#[test]
fn each_rampage_opens_with_its_own_medal_after_the_one_before_it()
{
    // The medals are numbered like the scripts, the jobs in the order they come.
    let pairs = [("ram2", "3"), ("ram3", "4"), ("ram4", "5"), ("ram5", "2")];
    let mut done = vec!["missions/m_chn1".to_string(), "missions/m_trv3".to_string(), "optional-jobs/sc_rc_ram1".to_string()];
    for (job, medal) in pairs
    {
        let next = [format!("optional-jobs/sc_rc_{job}"), format!("gold-rampages/gold-rampage-{medal}")];
        let last = "optional-jobs/sc_rc_ram5";
        let items = [next[0].as_str(), next[1].as_str(), last];
        let states = shipped_states(ADAPTER_V, &done.iter().map(String::as_str).collect::<Vec<_>>(), "", items).map(|(_, state)| return state);
        assert_eq!(states, ["now", "now", if job == "ram5" { "now" } else { "later" }], "{job}");
        done.push(next[0].clone());
    }
}

#[test]
fn every_shipped_story_covers_its_checklist_and_can_be_played_to_the_end()
{
    let set = shipped_packages();
    // Each game is played on its own thread: that is hundreds of saves.
    let stories: usize = std::thread::scope(|scope| {
        let games: Vec<_> = set.records().iter().map(|record| return scope.spawn(|| return check_shipped_story(&set, record))).collect();
        return games.into_iter().map(|game| return usize::from(game.join().expect("the story holds"))).sum();
    });
    assert!(stories > 3, "only {stories} shipped packages tell a story");
}

/// Whether the package tells a story, which must then hold.
fn check_shipped_story(set: &crate::package_store::PackageSet, record: &crate::package_store::PackageRecord) -> bool
{
    let progress = super::super::read_progress(record, &set.codecs_of(&record.id), std::path::Path::new("no-such-game"));
    let progress = progress.unwrap_or_else(|error| panic!("{}: {error}", record.id));
    let Some((progress, story)) = progress.as_ref().and_then(|progress| return Some((progress, progress.story.as_ref()?))) else
    {
        return false;
    };
    let keys = progress.categories.iter().flat_map(|category| {
        return category.items.iter().map(|item| return item_key(&category.id, &item.id));
    });
    let unsaid: Vec<String> = keys.filter(|key| return !story.windows_of.contains_key(key)).collect();
    assert_eq!(unsaid, Vec::<String>::new(), "{}: the story does not say when these open", record.id);
    assert_eq!(left_after_playing(progress, story), Vec::<String>::new(), "{}: these can never be done", record.id);
    return true;
}

/// The sample story with facts on a date, and the people who give the missions.
fn told_story() -> String
{
    let facts = "hours = [\"20:00\", \"6:00\"]\nneeds = [\"a car\"]\nrisk = { text = \"Police\", until = \"missions/second\" }\nnote = \"She moves away.\"";
    let people = "\n[[person]]\nname = \"Ann\"\nitems = [\"missions/first\", \"dates/ann\"]\n\n[[person]]\nname = \"Tom\"\nitems = [\"missions/last\"]\n";
    return format!("{}{people}", STORY.replace("note = \"She moves away.\"", facts));
}

#[test]
fn hours_that_are_no_times_are_refused()
{
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    for facts in ["hours = [\"20\", \"6:00\"]", "hours = [\"20:00\", \"6:00\"]\nwhen = \"At night\""]
    {
        let story = STORY.replace("note = \"She moves away.\"", facts);
        assert!(parse_story(&story, &progress).is_err(), "{facts}");
    }
}

#[test]
fn facts_are_told_apart_and_a_risk_only_while_it_lasts()
{
    let story = told_story();
    let early = standing_of(&story, &["missions/first"], Some(false));
    let ann = early.of("dates", "ann").expect("she is not met yet");
    assert_eq!(ann.facts.hours.as_ref().map(|hours| return hours.is_closed()), Some(false), "nobody asked for the time yet");
    assert_eq!(ann.facts.risk.as_deref(), Some("Police, until “Second”"));
    assert!(ann.is_better_later(), "the police are gone after the second mission");
    assert_eq!(ann.advice().as_deref(), Some("Time: 20:00 to 6:00. Needs: a car. Careful: Police, until “Second”. She moves away."));
    let rows = ann.when_rows();
    assert_eq!(rows.iter().map(|row| return (row.label, row.names.join(", "))).collect::<Vec<_>>(), [("Ends with", "The Bridge".to_string())]);

    let later = standing_of(&story, &["missions/first", "missions/second"], Some(false));
    assert_eq!(later.of("dates", "ann").expect("she is not met yet").facts.risk, None, "the police is gone");
    assert!(!later.of("dates", "ann").expect("she is not met yet").is_better_later(), "nothing speaks against it any more");

    let first = standing_of(&story, &[], Some(false));
    let rows = first.of("missions", "bridge").expect("not done").when_rows();
    assert_eq!(rows, [WhenRow { label: "Opens after", names: vec!["Second".to_string()], more: Some("2 missions away".to_string()) }]);
}

#[test]
fn an_item_waits_for_the_mission_right_before_it_and_not_for_what_that_one_asks_for()
{
    let told = |after: &str, done: &[&str]| {
        let story = STORY.replace("after = [\"missions/third\", { of = [\"tags/*\"], done = 2 }]", after);
        let standing = standing_of(&story, done, Some(false));
        let last = standing.of("missions", "last").expect("not done");
        let names = last.when_rows().first().map(|row| return row.names.join(", "));
        return (last.hint().expect("it waits"), names.expect("it says for what"));
    };
    let right_before = ("after “The Bridge”".to_string(), "The Bridge".to_string());
    assert_eq!(told("after = [\"missions/first\", \"missions/bridge\"]", &[]), right_before);
    assert_eq!(told("after = [\"missions/bridge\", \"missions/second\"]", &["missions/first"]), right_before);
    let apart = told("after = [\"dates/ann\", \"missions/bridge\"]", &["missions/first"]);
    assert_eq!(apart, ("after “The Bridge” and 1 more".to_string(), "The Bridge, Ann".to_string()), "neither asks for the other");
}

#[test]
fn it_is_known_who_gives_an_item_even_when_it_is_done()
{
    let standing = standing_of(&told_story(), &["missions/first"], Some(false));
    assert_eq!(standing.people(), ["Ann", "Tom"]);
    assert_eq!(standing.giver_of("missions", "first"), Some("Ann"));
    assert_eq!(standing.giver_of("missions", "second"), None);
}

#[test]
fn facts_and_people_that_cannot_be_right_are_refused()
{
    let with = |from: &str, to: &str| return refused(&told_story().replace(from, to));
    assert!(with("items = [\"missions/last\"]\n", "items = [\"dates/ann\"]\n").contains("given by `Ann` and by `Tom`"));
    assert!(with("name = \"Tom\"", "name = \"Ann\"").contains("a name of their own"));
    assert!(with("until = \"missions/second\" }", "until = \"missions/none\" }").contains("missions/none"));
    assert!(with("until = \"missions/second\" }", "until = \"missions/*\" }").contains("more than one thing"));
    assert!(with("hours = [\"20:00\", \"6:00\"]", "when = \" \"").contains("is empty"));
}

#[test]
fn it_is_known_who_of_the_characters_can_do_an_item()
{
    let story = told_story() + "\n[[character]]\nname = \"Ed\"\nitems = [\"missions/first\", \"missions/second\"]\n\n[[character]]\nname = \"Flo\"\nitems = [\"missions/second\"]\n";
    let standing = standing_of(&story, &[], Some(false));
    assert_eq!(standing.characters(), ["Ed", "Flo"]);
    assert_eq!(standing.who_can("missions", "first"), ["Ed"]);
    assert_eq!(standing.who_can("missions", "second"), ["Ed", "Flo"]);
    assert!(standing.who_can("missions", "bridge").is_empty(), "anyone can do what no character has to themself");
    assert!(refused(&story.replace("Flo", "Ed")).contains("a name of their own"));
}

/// Each mission on the road with what it opens, whom the player meets, and what it ends.
fn road_in_words(standing: &StoryStanding) -> Vec<String>
{
    let names = |items: &[StoryItem]| return items.iter().map(|item| return item.name.as_str()).collect::<Vec<_>>().join(" ");
    let milestones = standing.road().flat_map(|(_, missions)| return missions);
    return milestones
        .filter(|milestone| return milestone.changes_something())
        .map(|milestone| {
            return format!("{}: +{} @{} -{}", milestone.mission.name, names(&milestone.opens), milestone.people.join(" "), names(&milestone.ends));
        })
        .collect();
}

#[test]
fn each_mission_on_the_road_tells_what_it_opens_and_what_it_ends()
{
    let fresh = standing_of(STORY, &[], Some(false));
    let parts: Vec<(&str, usize)> = fresh.road().map(|(part, missions)| return (part.name.as_str(), missions.len())).collect();
    assert_eq!(parts, [("The island", 3), ("The mainland", 2)]);
    assert_eq!(road_in_words(&fresh), ["First: +Ann @ -", "Second: +Bea @ -", "The Bridge: + @ -Ann", "Third: + @ -Bea"], "the choice about Bea is made in the third");
    let later = standing_of(STORY, &["missions/first", "missions/second", "dates/ann"], Some(false));
    assert_eq!(road_in_words(&later), ["Third: + @ -Bea"], "what is done or open goes without saying");
}

#[test]
fn a_mission_names_the_missions_that_open_with_it()
{
    let leads_to = |standing: &StoryStanding, mission: &str| {
        let milestone = standing.milestone("missions", mission).expect("it is on the road");
        return milestone.leads_to.iter().map(|next| return next.name.clone()).collect::<Vec<String>>();
    };
    let fresh = standing_of(STORY, &[], Some(false));
    assert_eq!(leads_to(&fresh, "first"), ["Second"]);
    let later = standing_of(STORY, &["missions/first"], Some(false));
    assert!(leads_to(&later, "first").is_empty(), "what it opened can be played now");
    assert!(fresh.milestone("dates", "ann").is_none(), "only the missions of the story are milestones");
}

#[test]
fn what_waits_for_more_than_missions_is_not_told_at_a_mission()
{
    let both = format!("{STORY}\n[[available]]\nitems = [\"tags/tag-3\"]\nafter = [\"missions/first\", \"tags/tag-1\"]\n").replace("\"tags/*\"]\n\n[[available]]\nitems = [\"missions/second\"]", "\"tags/tag-1\"]\n\n[[available]]\nitems = [\"missions/second\"]");
    let told = road_in_words(&standing_of(&both, &[], Some(false)));
    assert!(!told.iter().any(|mission| return mission.contains("Tag")), "{told:?}");
}

#[test]
fn someone_who_gives_missions_is_met_with_the_mission_before_the_first_of_theirs()
{
    let people = "\n[[person]]\nname = \"Ann\"\nitems = [\"missions/first\", \"missions/third\"]\n\n[[person]]\nname = \"Tom\"\nitems = [\"missions/bridge\", \"missions/last\"]\n";
    let fresh = road_in_words(&standing_of(&format!("{STORY}{people}"), &[], Some(false)));
    assert_eq!(fresh.get(1).map(String::as_str), Some("Second: +Bea @Tom -"), "{fresh:?}");
    assert!(!fresh.iter().any(|mission| return mission.contains("@Ann")), "Ann gives the first one: {fresh:?}");
}
