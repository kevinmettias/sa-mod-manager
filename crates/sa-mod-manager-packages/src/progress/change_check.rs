//! What a change of a save does to its game: the checklist and the story are held
//! against the save as it is after all changes together, so that marking a whole
//! chain is fine where its last link alone is not. The window and the commands ask
//! this before they write.

use crate::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use sa_mod_manager_foundation::sentences::as_sentence;
use super::changes::{ChangedItem, Evaluated, changed_items};
use super::early::Early;
use super::field_rules::FieldsThenAndNow;
use super::item_fields::{ItemFields, list_of};
use super::item_patterns::matches_pattern;
use super::marking::ItemMark;
use super::marks::ManualMarks;
use super::report::{ProgressReport, evaluate_progress};
use super::schema::{ProgressCategory, ProgressLayout};
use super::story::{Availability, MissedBy, StoryStanding, item_key, quoted};

#[cfg(test)]
mod tests;

/// How much stands against a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingLevel
{
    /// Harmless, but good to know.
    Note,
    /// It is written only after the user has agreed to it by name.
    Risky,
    /// It is never written.
    Stops,
}

/// What there is to say of one change of a save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeFinding
{
    pub level: FindingLevel,
    /// The change it is about: `category/item` for a marked item, the address of
    /// the field for an edit.
    pub id: String,
    /// The change as people know it.
    pub what: String,
    /// Why it matters, one sentence each.
    pub why: Vec<String>,
}

impl ChangeFinding
{
    /// Whether `name` means this change: its id, as it is or with `:` between the
    /// category and the item, or a pattern that says more than "everything".
    pub fn is_named(&self, name: &str) -> bool
    {
        let name = match name.split_once(':')
        {
            Some((category, item)) => format!("{category}/{item}"),
            None => name.to_string(),
        };
        return name.chars().any(|letter| return letter.is_alphanumeric()) && matches_pattern(&name, &self.id);
    }
}

/// One field that was edited by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditedField
{
    /// As the user named it.
    pub address: String,
    /// The fields of the layout it changed.
    pub fields: Vec<String>,
}

/// What the user asked for, to hold the findings against.
#[derive(Clone, Copy, Debug, Default)]
pub struct AskedChanges<'a>
{
    pub marks: &'a [ItemMark],
    pub edits: &'a [EditedField],
}

/// What a change does to the checklist, and what stands against it.
#[derive(Clone, Debug, Default)]
pub struct CheckedChanges
{
    pub items: Vec<ChangedItem>,
    /// The worst first; one for each change and level.
    pub findings: Vec<ChangeFinding>,
}

/// How many items a finding names.
const NAMED_ITEMS: usize = 5;

/// Hold a changed save against what the package says of its game.
pub fn check_changes(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
    asked: AskedChanges<'_>,
) -> CheckedChanges
{
    let marks = ManualMarks::default();
    let was = evaluate_progress(progress, before, &marks);
    let is = evaluate_progress(progress, after, &marks);
    let items = changed_items(Evaluated { progress, report: &was }, Evaluated { progress, report: &is });
    let mut check = ChangeCheck {
        progress,
        was: &was,
        is: &is,
        asked,
        items: &items,
        places: ItemFields::read(progress, after),
        found: BTreeMap::new(),
    };
    check.done_too_early();
    check.done_against_the_package(after);
    check.no_longer_led_up_to();
    check.no_longer_possible();
    check.fields_against_the_rules(before, after);
    check.numbers_of_another_script(before, after);
    let findings = check.findings();
    return CheckedChanges { items, findings };
}

struct ChangeCheck<'a>
{
    progress: &'a ProgressLayout,
    was: &'a ProgressReport,
    is: &'a ProgressReport,
    asked: AskedChanges<'a>,
    items: &'a [ChangedItem],
    /// Which fields of the save hold which items.
    places: ItemFields,
    /// The reasons by how bad they are and by the change they are about.
    found: BTreeMap<(std::cmp::Reverse<FindingLevel>, String), Vec<String>>,
}

impl<'a> ChangeCheck<'a>
{
    fn find(&mut self, level: FindingLevel, change: String, why: String)
    {
        let reasons = self.found.entry((std::cmp::Reverse(level), change)).or_default();
        if !reasons.contains(&why)
        {
            reasons.push(why);
        }
    }

    fn changed_to(&self, is_done: bool) -> impl Iterator<Item = &'a ChangedItem> + use<'a>
    {
        return self.items.iter().filter(move |item| return item.is_done == is_done);
    }

    /// Items that are done now and that the story does not offer.
    fn done_too_early(&mut self)
    {
        let Some((was, is)) = self.was.story.as_ref().zip(self.is.story.as_ref()) else
        {
            return;
        };
        let waits_already = self.marked_too_early(is);
        for item in self.changed_to(true)
        {
            let key = item_key(&item.category_id, &item.id);
            let Early { level: Some(level), reason } = self.early_of(item) else
            {
                continue;
            };
            let (level, words) = match (is.too_early(&key), was.of(&item.category_id, &item.id).map(|then| return &then.availability))
            {
                (Some(standing), _) => (level, too_early_in_words(standing)),
                // What was missed can only be had this way, and nothing waits for it.
                (None, Some(Availability::Missed { by })) => (level.min(FindingLevel::Note), missed_in_words(by)),
                _ => continue,
            };
            let change = match self.change_behind(&key)
            {
                // What comes along with a mark stands for itself, and what waits for
                // the same as the mark was told with it.
                behind if behind != key && self.is_marked(&behind) =>
                {
                    let waiting = is.too_early(&key).map(waits_for).unwrap_or_default();
                    if !waiting.is_empty() && waiting.iter().all(|name| return waits_already.contains(name))
                    {
                        continue;
                    }
                    key.clone()
                }
                behind => behind,
            };
            let sentence = if change != key
            {
                format!("It makes “{}” done, and the game {words}.", item.name)
            }
            else if self.asked.marks.is_empty() || self.is_marked(&key)
            {
                format!("The game {words}.")
            }
            else
            {
                format!("It becomes done along with the marks, and the game {words}.")
            };
            self.find(level, change.clone(), sentence);
            if let Some(reason) = reason.filter(|_| return is.too_early(&key).is_some())
            {
                self.find(level, change, as_sentence(&reason));
            }
        }
    }

    fn is_marked(&self, key: &str) -> bool
    {
        return self.asked.marks.iter().any(|mark| return item_key(&mark.category, &mark.item) == key);
    }

    /// What the items wait for that the user marks done too early.
    fn marked_too_early(&self, story: &StoryStanding) -> BTreeSet<String>
    {
        let done = self.asked.marks.iter().filter(|mark| return mark.done);
        let waiting = done.filter_map(|mark| return story.too_early(&item_key(&mark.category, &mark.item)));
        return waiting.flat_map(waits_for).collect();
    }

    /// Items that an edited field changed, and that the package does not mark.
    fn done_against_the_package(&mut self, after: &AnnotatedLayout)
    {
        let value_of = |path: &str| return after.fields.iter().find(|field| return field.path == path).map(|field| return &field.value);
        for item in self.items
        {
            let key = item_key(&item.category_id, &item.id);
            let Some((category, index)) = self.definition(item) else
            {
                continue;
            };
            let change = self.change_behind(&key);
            if self.is_marked(&change)
            {
                continue;
            }
            if let Some(reason) = category.mark_rule(index).refusal(item.is_done)
            {
                let state = if item.is_done { "done" } else { "not done" };
                let why = format!("It makes “{}” {state}, which the checklist does not mark that way: {reason}.", item.name);
                self.find(category.mark_rule(index).by_hand(), change, why);
                continue;
            }
            let need = category.mark_rule(index).needs.as_ref().filter(|_| return item.is_done);
            if let Some(need) = need.filter(|need| return value_of(&need.field).and_then(|value| return need.condition.evaluate(value)) == Some(false))
            {
                self.find(category.mark_rule(index).by_hand(), change, format!("It makes “{}” done: {}.", item.name, need.reason));
            }
        }
        let not_counted: Vec<(String, String)> = self
            .is
            .categories
            .iter()
            .zip(&self.was.categories)
            .filter(|(is, was)| return is.not_counted != was.not_counted)
            .filter_map(|(is, _)| return Some((is.id.clone(), format!("{}: {}.", is.name, is.not_counted.as_ref()?))))
            .collect();
        let unread: Vec<(String, String)> = self
            .is
            .categories
            .iter()
            .zip(&self.was.categories)
            .filter(|(is, was)| {
                let is_read = |states: &[Option<bool>]| return states.iter().any(Option::is_some);
                return is_read(&was.item_states) && !is_read(&is.item_states);
            })
            .map(|(is, _)| {
                let why = is.unknown_reason.as_ref().map(|reason| return format!(": {}", reason.trim_end_matches('.'))).unwrap_or_default();
                return (is.id.clone(), format!("The save no longer says what of “{}” is done{why}.", is.name));
            })
            .collect();
        for (category, why) in unread
        {
            let change = self.change_behind(&item_key(&category, ""));
            self.find(FindingLevel::Risky, change, why);
        }
        for (category, why) in not_counted
        {
            let change = self.change_behind(&item_key(&category, ""));
            self.find(FindingLevel::Note, change, why);
        }
    }

    /// Items that stay done while what the story asks for before them no longer is.
    fn no_longer_led_up_to(&mut self)
    {
        let (Some(story), Some((was, is))) = (&self.progress.story, self.was.story.as_ref().zip(self.is.story.as_ref())) else
        {
            return;
        };
        let undone: Vec<String> = self.changed_to(false).map(|item| return item_key(&item.category_id, &item.id)).collect();
        let newly_done: BTreeSet<String> = self.changed_to(true).map(|item| return item_key(&item.category_id, &item.id)).collect();
        let mut waiting: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for item in &is.done_too_early
        {
            let key = item_key(&item.category_id, &item.id);
            let may_be_early = self.early_at(&item.category_id, &item.id).level.is_none();
            if may_be_early || was.too_early(&key).is_some() || newly_done.contains(&key)
            {
                continue;
            }
            let asked_for: Vec<&String> = undone.iter().filter(|needed| return story.asks_for(&key, needed)).collect();
            if asked_for.is_empty()
            {
                waiting.entry(self.change_behind(&key)).or_default().push(item.name.clone());
            }
            for needed in asked_for
            {
                waiting.entry(self.change_behind(needed)).or_default().push(item.name.clone());
            }
        }
        for (change, names) in waiting
        {
            let stay = if names.len() == 1 { "stays" } else { "stay" };
            self.find(FindingLevel::Risky, change, format!("{} {stay} done, and the story asks for this first.", shortened(&names)));
        }
    }

    /// Items that can no longer be done after the change, and could be before it.
    fn no_longer_possible(&mut self)
    {
        let (Some(story), Some((was, is))) = (&self.progress.story, self.was.story.as_ref().zip(self.is.story.as_ref())) else
        {
            return;
        };
        let newly_done: Vec<String> = self.changed_to(true).map(|item| return item_key(&item.category_id, &item.id)).collect();
        let mut lost: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for item in is.missed()
        {
            let key = item_key(&item.category_id, &item.id);
            match was.of(&item.category_id, &item.id).map(|then| return &then.availability)
            {
                Some(Availability::Missed { .. } | Availability::Unsaid) => continue,
                // It was done, and is not any more.
                None =>
                {
                    let change = self.change_behind(&key);
                    self.find(FindingLevel::Risky, change, format!("“{}” cannot be done again in this game.", item.name));
                    continue;
                }
                Some(Availability::Now { .. } | Availability::Later(_)) => {}
            }
            let closers = newly_done.iter().find(|closer| return story.leads_to_the_end_of(&key, closer));
            let change = self.change_behind(closers.unwrap_or(&key));
            lost.entry(change).or_default().push(item.name.clone());
        }
        for (change, names) in lost
        {
            let why = format!("{} can no longer be done after it, and would stay missing.", shortened(&names));
            self.find(FindingLevel::Risky, change, why);
        }
    }

    fn fields_against_the_rules(&mut self, before: &AnnotatedLayout, after: &AnnotatedLayout)
    {
        if self.progress.field_rules.is_empty()
        {
            return;
        }
        let fields = FieldsThenAndNow::new(before, after);
        for rule in &self.progress.field_rules
        {
            let left = |items: &[String]| return self.names_of_undone(items);
            for broken in rule.broken((before, &fields), left)
            {
                let is_edited = |path: &str| {
                    return self.asked.edits.iter().find(|edit| return edit.fields.iter().any(|field| return field == path));
                };
                let edit = is_edited(&broken.field).or_else(|| return is_edited(broken.other.as_deref()?));
                // What a mark writes along is the package's own doing.
                if edit.is_none() && broken.what.is_empty() && !self.asked.marks.is_empty()
                {
                    continue;
                }
                let change = edit.map_or_else(|| return self.change_behind(""), |edit| return edit.address.clone());
                let why = if broken.what.is_empty() { as_sentence(&rule.reason) } else { format!("{}: {}.", as_sentence(&broken.what).trim_end_matches('.'), rule.reason.trim_end_matches('.')) };
                self.find(rule.level, change, why);
            }
        }
    }

    /// A script finds its numbers by where they stand. When the save's own count does not
    /// fit the checklist, a mod has another script, and what the package knows as one
    /// thing can be another there.
    fn numbers_of_another_script(&mut self, before: &AnnotatedLayout, after: &AnnotatedLayout)
    {
        let Some(doubt) = &self.was.count_doubt else
        {
            return;
        };
        let is_counted = |id: &str| return self.progress.categories.iter().any(|category| return category.id == id && category.counts_toward_game_percent);
        let lists = self.places.lists_of(is_counted);
        let fields = FieldsThenAndNow::new(before, after);
        let is_changed = |path: &&str| return list_of(path).is_some_and(|list| return lists.contains(list)) && fields.is_changed(path);
        let changed: BTreeSet<&str> = after.fields.iter().map(|field| return field.path.as_str()).filter(is_changed).collect();
        let mut behind: BTreeSet<String> = BTreeSet::new();
        for path in changed
        {
            let edit = self.asked.edits.iter().find(|edit| return edit.fields.iter().any(|field| return field == path));
            let marks = self.asked.marks.iter().map(|mark| return item_key(&mark.category, &mark.item));
            match edit
            {
                Some(edit) => drop(behind.insert(edit.address.clone())),
                None if self.asked.marks.is_empty() => drop(behind.insert(self.change_behind(""))),
                None => behind.extend(marks),
            }
        }
        let why = as_sentence(&format!("{doubt}, so this may be the script of a mod, which can keep something else in this number"));
        for change in behind
        {
            self.find(FindingLevel::Risky, change, why.clone());
        }
    }

    /// The names of those of some items that are not done after the change.
    fn names_of_undone(&self, items: &[String]) -> Vec<String>
    {
        let mut names = Vec::new();
        for (category, report) in self.progress.categories.iter().zip(&self.is.categories)
        {
            for (item, state) in category.items.iter().zip(&report.item_states)
            {
                if *state == Some(false) && items.contains(&item_key(&category.id, &item.id))
                {
                    names.push(format!("“{}”", item.name));
                }
            }
        }
        return names;
    }

    fn definition(&self, item: &ChangedItem) -> Option<(&'a ProgressCategory, usize)>
    {
        return self.defined(&item.category_id, &item.id);
    }

    fn defined(&self, category: &str, item: &str) -> Option<(&'a ProgressCategory, usize)>
    {
        let category = self.progress.categories.iter().find(|known| return known.id == category)?;
        let index = category.items.iter().position(|known| return known.id == item)?;
        return Some((category, index));
    }

    fn early_of(&self, item: &ChangedItem) -> Early
    {
        return self.early_at(&item.category_id, &item.id);
    }

    fn early_at(&self, category: &str, item: &str) -> Early
    {
        return self.defined(category, item).map(|(category, index)| return category.early_of(index)).unwrap_or_default();
    }

    /// The change the user asked for that an item follows from: itself, the edited
    /// field that holds it, or the nearest there is.
    fn change_behind(&self, item: &str) -> String
    {
        let key_of = |mark: &ItemMark| return item_key(&mark.category, &mark.item);
        if self.asked.marks.iter().any(|mark| return key_of(mark) == item)
        {
            return item.to_string();
        }
        let holds = |field: &String| {
            return self.places.at(field).iter().any(|held| return item_key(&held.category_id, &held.id) == item);
        };
        if let Some(edit) = self.asked.edits.iter().find(|edit| return edit.fields.iter().any(holds))
        {
            return edit.address.clone();
        }
        let category = item.split_once('/').map(|(category, _)| return category);
        let of_category = self.asked.marks.iter().find(|mark| return Some(mark.category.as_str()) == category);
        return of_category
            .or(self.asked.marks.first())
            .map(key_of)
            .or_else(|| return self.asked.edits.first().map(|edit| return edit.address.clone()))
            .unwrap_or_else(|| return if item.is_empty() { "save".to_string() } else { item.trim_end_matches('/').to_string() });
    }

    fn findings(self) -> Vec<ChangeFinding>
    {
        let name_of = |change: &str| {
            let Some((category, item)) = change.split_once('/') else
            {
                return change.to_string();
            };
            let category = self.progress.categories.iter().find(|known| return known.id == category);
            let named = category.and_then(|known| {
                let item = known.items.iter().find(|known| return known.id == item)?;
                return Some(format!("{}: {}", known.name, item.name));
            });
            return named.unwrap_or_else(|| return change.to_string());
        };
        return self
            .found
            .iter()
            .map(|((level, change), why)| {
                return ChangeFinding { level: level.0, id: change.clone(), what: name_of(change), why: why.clone() };
            })
            .collect();
    }
}

/// The names of what an item waits for.
fn waits_for(standing: &Availability) -> Vec<String>
{
    return match standing
    {
        Availability::Later(waiting) => waiting.after.clone(),
        _ => Vec::new(),
    };
}

/// How the story stands to an item that is done too early, as the end of a sentence.
fn too_early_in_words(standing: &Availability) -> String
{
    return match standing
    {
        Availability::Later(waiting) if !waiting.after.is_empty() => format!("offers it only after {}", quoted(&waiting.after)),
        Availability::Missed { by } => format!("cannot offer it any more: {}", missed_by_in_words(by)),
        _ => "does not offer it yet".to_string(),
    };
}

fn missed_in_words(by: &MissedBy) -> String
{
    return format!("no longer offers it: {}", missed_by_in_words(by));
}

fn missed_by_in_words(by: &MissedBy) -> String
{
    return match by
    {
        MissedBy::Ended(name) => format!("it ended with “{name}”"),
        MissedBy::Lost(name) if name.is_empty() => "what it needs can no longer be done".to_string(),
        MissedBy::Lost(name) => format!("it needs “{name}”, which can no longer be done"),
    };
}

/// `“One”, “Two” and 3 more`.
fn shortened(names: &[String]) -> String
{
    let named = names.get(..NAMED_ITEMS).unwrap_or(names);
    return match names.len().saturating_sub(named.len())
    {
        0 => quoted(named),
        more => format!("{} and {more} more", named.iter().map(|name| return format!("“{name}”")).collect::<Vec<_>>().join(", ")),
    };
}
