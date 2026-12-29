//! The `story.toml` file, strictly parsed. Every reference has to name an item
//! of the checklist or an event of the same file.

use crate::prelude::*;
use super::facts::{Facts, Risk};
use super::hours::{Clock, Hours};
use super::super::applies::AppliesWhen;
use super::{Characters, Need, OwnText, People, Story, StoryEvent, StoryPart, Window, item_key};
use super::super::item_patterns::matches_pattern;
use super::super::schema::ProgressLayout;
use super::super::state_schema::{StateSchema, resolve_event_state};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoryFile
{
    #[serde(default, rename = "story_part")]
    parts: Vec<PartSchema>,
    #[serde(default, rename = "story_event")]
    events: Vec<EventSchema>,
    #[serde(default, rename = "available")]
    windows: Vec<WindowSchema>,
    #[serde(default, rename = "person")]
    people: Vec<PersonSchema>,
    #[serde(default, rename = "character")]
    characters: Vec<CharacterSchema>,
    #[serde(default, rename = "wording")]
    wordings: Vec<WordingSchema>,
    clock: Option<Clock>,
}

/// What the items bring in the saves that `when` is for, and what to know about them there.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WordingSchema
{
    when: AppliesWhen,
    text: Vec<TextSchema>,
}

/// A text takes the place of the one in `[[available]]`, and an empty one leaves it out.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextSchema
{
    items: Vec<String>,
    reward: Option<String>,
    note: Option<String>,
}

/// Who gives the player these items.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonSchema
{
    name: String,
    items: Vec<String>,
}

/// One of several the player can be, and what only some of them can do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CharacterSchema
{
    name: String,
    items: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartSchema
{
    id: String,
    name: String,
    items: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EventSchema
{
    id: String,
    name: String,
    #[serde(default)]
    decided_in: Vec<String>,
    state: StateSchema,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowSchema
{
    items: Vec<String>,
    /// The saves this table is for, where a mod gives an item under other conditions.
    only_for: Option<AppliesWhen>,
    #[serde(default)]
    after: Vec<NeedSchema>,
    #[serde(default)]
    after_any: Vec<NeedSchema>,
    #[serde(default)]
    until: Vec<String>,
    /// What closes this window takes back what was done in it as well.
    #[serde(default)]
    taken_back: bool,
    /// Each of the items opens after the one before it.
    #[serde(default)]
    in_order: bool,
    /// From when to when of a day, or in words what is no such span.
    hours: Option<[String; 2]>,
    when: Option<String>,
    call: Option<String>,
    place: Option<String>,
    #[serde(default)]
    needs: Vec<String>,
    reward: Option<String>,
    risk: Option<RiskSchema>,
    note: Option<String>,
}

/// A risk that is always there, or one that something puts an end to.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RiskSchema
{
    Always(String),
    Until(PassingRiskSchema),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PassingRiskSchema
{
    text: String,
    until: String,
}

impl WindowSchema
{
    fn facts(&self) -> Facts
    {
        return Facts {
            hours: None,
            when: self.when.clone(),
            call: self.call.clone(),
            place: self.place.clone(),
            needs: self.needs.clone(),
            steps: None,
            price: None,
            training: Vec::new(),
            reward: self.reward.clone(),
            risk: None,
            risk_passes: false,
            note: self.note.clone(),
        };
    }
}

/// A reference, all of which has to be done, or a number of several.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum NeedSchema
{
    All(String),
    Some(SomeSchema),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SomeSchema
{
    of: Vec<String>,
    done: usize,
}

/// Read a package's `story.toml` for its checklist.
pub fn parse_story(text: &str, progress: &ProgressLayout) -> Result<Story, AppError>
{
    let file: StoryFile = toml::from_str(text).map_err(|err| return invalid(&err.to_string()))?;
    if file.windows.is_empty()
    {
        return Err(invalid("it declares no [[available]] table"));
    }
    let references = References::new(progress, &file.events)?;
    let mut story = Story::default();
    let mut seen = BTreeSet::new();
    for part in &file.parts
    {
        if part.id.is_empty() || part.name.is_empty() || !seen.insert(part.id.as_str())
        {
            return Err(invalid(&format!("story part `{}` needs an id of its own and a name", part.id)));
        }
        story.parts.push(StoryPart {
            id: part.id.clone(),
            name: part.name.clone(),
            items: references.items(&part.items)?,
        });
    }
    for event in &file.events
    {
        story.events.push(StoryEvent {
            key: event_key(&event.id),
            name: event.name.clone(),
            decided_in: references.items(&event.decided_in)?,
            state: resolve_event_state(&event.id, &event.state)?,
        });
    }
    for window in &file.windows
    {
        let items = references.items(&window.items)?;
        let shared = Window {
            only_for: window.only_for.clone(),
            after: references.needs(&window.after)?,
            after_any: references.needs(&window.after_any)?,
            until: references.all(&window.until)?,
            is_taken_back: window.taken_back,
            facts: checked_facts(window)?,
            risk: window.risk.as_ref().map(|risk| return references.risk(risk)).transpose()?,
        };
        if window.in_order
        {
            let mut before = None;
            for key in items
            {
                let mut step = shared.clone();
                step.after.extend(before.map(|before| return Need { of: vec![before], done: 1 }));
                before = Some(key.clone());
                story.add_window(step, vec![key]);
            }
        }
        else
        {
            story.add_window(shared, items);
        }
    }
    for wording in &file.wordings
    {
        for text in &wording.text
        {
            if text.reward.is_none() && text.note.is_none()
            {
                return Err(invalid(&format!("a `wording` has neither a reward nor a note for `{}`", text.items.join("`, `"))));
            }
            story.own_texts.push(OwnText {
                when: wording.when.clone(),
                items: references.items(&text.items)?,
                reward: text.reward.clone(),
                note: text.note.clone(),
            });
        }
    }
    story.opens_in = opening_parts(&story);
    story.people = people(&file.people, &references)?;
    story.characters = characters(&file.characters, &references)?;
    story.clock = file.clock;
    return Ok(story);
}

fn characters(schemas: &[CharacterSchema], references: &References) -> Result<Characters, AppError>
{
    let mut characters = Characters::default();
    for schema in schemas
    {
        if schema.name.trim().is_empty() || characters.names.contains(&schema.name)
        {
            return Err(invalid(&format!("character `{}` needs a name of their own", schema.name)));
        }
        let place = characters.names.len();
        for key in references.items(&schema.items)?
        {
            let can_do = characters.who_can.entry(key).or_default();
            if !can_do.contains(&place)
            {
                can_do.push(place);
            }
        }
        characters.names.push(schema.name.clone());
    }
    return if characters.names.len() == 1 { Err(invalid("one `character` alone says nothing; leave it out")) } else { Ok(characters) };
}

fn people(schemas: &[PersonSchema], references: &References) -> Result<People, AppError>
{
    let mut people = People::default();
    for schema in schemas
    {
        if schema.name.trim().is_empty() || people.names.contains(&schema.name)
        {
            return Err(invalid(&format!("person `{}` needs a name of their own", schema.name)));
        }
        for key in references.items(&schema.items)?
        {
            if let Some(other) = people.giver_of.insert(key.clone(), people.names.len())
            {
                let other = people.names.get(other).map_or("", String::as_str);
                return Err(invalid(&format!("`{key}` is given by `{other}` and by `{}`", schema.name)));
            }
        }
        people.names.push(schema.name.clone());
    }
    return Ok(people);
}

/// The facts of a window, none of which may be empty.
fn checked_facts(window: &WindowSchema) -> Result<Facts, AppError>
{
    let mut facts = window.facts();
    if let Some(span) = &window.hours
    {
        let hours = Hours::parse(span).filter(|_| return window.when.is_none());
        let refused = || return invalid(&format!("the `hours` of `{}` are two times like \"9:00\", and stand without a `when`", window.items.join("`, `")));
        facts.hours = Some(hours.ok_or_else(refused)?);
    }
    let lone = [&facts.when, &facts.call, &facts.place, &facts.reward, &facts.note];
    if lone.into_iter().flatten().chain(&facts.needs).any(|text| return text.trim().is_empty())
    {
        return Err(invalid(&format!("a fact about `{}` is empty; leave it out", window.items.join("`, `"))));
    }
    if window.taken_back && window.until.is_empty()
    {
        return Err(invalid(&format!("`{}` is `taken_back`, and no `until` says by what", window.items.join("`, `"))));
    }
    return Ok(facts);
}

fn event_key(id: &str) -> String
{
    return item_key("event", id);
}

fn invalid(reason: &str) -> AppError
{
    return AppError::Usage(format!("invalid story.toml: {reason}"));
}

/// Every key a reference can mean, items in the order of the checklist.
struct References
{
    items: Vec<String>,
    events: Vec<String>,
}

impl References
{
    fn new(progress: &ProgressLayout, events: &[EventSchema]) -> Result<Self, AppError>
    {
        let items = progress
            .categories
            .iter()
            .flat_map(|category| return category.items.iter().map(|item| return item_key(&category.id, &item.id)))
            .collect();
        let mut keys = Vec::new();
        for event in events
        {
            let key = event_key(&event.id);
            if event.id.is_empty() || event.name.is_empty() || keys.contains(&key)
            {
                return Err(invalid(&format!("story event `{}` needs an id of its own and a name", event.id)));
            }
            keys.push(key);
        }
        return Ok(Self { items, events: keys });
    }

    /// The keys that the patterns name, each once.
    fn all(&self, patterns: &[String]) -> Result<Vec<String>, AppError>
    {
        return named_by(patterns, self.items.iter().chain(&self.events));
    }

    fn items(&self, patterns: &[String]) -> Result<Vec<String>, AppError>
    {
        return named_by(patterns, self.items.iter());
    }

    fn risk(&self, risk: &RiskSchema) -> Result<Risk, AppError>
    {
        let (text, until) = match risk
        {
            RiskSchema::Always(text) => (text, None),
            RiskSchema::Until(passing) => (&passing.text, Some(&passing.until)),
        };
        if text.trim().is_empty()
        {
            return Err(invalid("a risk has no text"));
        }
        let ends = until.map(|until| return self.all(std::slice::from_ref(until))).transpose()?;
        return match ends.as_deref()
        {
            None => Ok(Risk { text: text.clone(), until: None }),
            Some([end]) => Ok(Risk { text: text.clone(), until: Some(end.clone()) }),
            Some(_) => Err(invalid(&format!("the risk `{text}` ends with more than one thing"))),
        };
    }

    fn needs(&self, needs: &[NeedSchema]) -> Result<Vec<Need>, AppError>
    {
        return needs
            .iter()
            .map(|need| {
                let (patterns, done) = match need
                {
                    NeedSchema::All(pattern) => (std::slice::from_ref(pattern), None),
                    NeedSchema::Some(some) => (some.of.as_slice(), Some(some.done)),
                };
                let of = self.all(patterns)?;
                let done = done.unwrap_or(of.len());
                if done == 0 || done > of.len()
                {
                    return Err(invalid(&format!("`{}`: {done} of {} items cannot be asked for", patterns.join("`, `"), of.len())));
                }
                return Ok(Need { of, done });
            })
            .collect();
    }
}

fn named_by<'k>(patterns: &[String], keys: impl Iterator<Item = &'k String> + Clone) -> Result<Vec<String>, AppError>
{
    let mut named: Vec<String> = Vec::new();
    for pattern in patterns
    {
        let before = named.len();
        let mut names_any = false;
        for key in keys.clone().filter(|key| return matches_pattern(pattern, key))
        {
            names_any = true;
            if !named.get(..before).is_some_and(|named| return named.contains(key))
            {
                named.push(key.clone());
            }
        }
        if !names_any
        {
            return Err(invalid(&format!("`{pattern}` names no item of the checklist and no event")));
        }
    }
    return Ok(named);
}

/// In which part each item opens: the last part that what it needs lies in.
/// Something that needs nothing is there from the first part on.
pub(super) fn opening_parts(story: &Story) -> BTreeMap<String, usize>
{
    let mut parts: BTreeMap<String, usize> = BTreeMap::new();
    for (index, part) in story.parts.iter().enumerate()
    {
        for key in &part.items
        {
            parts.entry(key.clone()).or_insert(index);
        }
    }
    let mut open: BTreeSet<&str> = BTreeSet::new();
    for key in story.windows_of.keys()
    {
        opening_part(story, key, &mut parts, &mut open);
    }
    return parts;
}

fn opening_part<'s>(story: &'s Story, key: &'s str, parts: &mut BTreeMap<String, usize>, asked: &mut BTreeSet<&'s str>) -> usize
{
    if let Some(part) = parts.get(key)
    {
        return *part;
    }
    // Items that wait for each other never open; they stand in the first part.
    if !asked.insert(key)
    {
        return 0;
    }
    let mut first = None;
    let windows: Vec<&'s Window> = story.windows_of(key).collect();
    for window in windows
    {
        let mut part = 0;
        for need in &window.after
        {
            part = part.max(part_of_need(story, need, parts, asked));
        }
        let any = window.after_any.iter().map(|need| return part_of_need(story, need, parts, asked)).min();
        part = part.max(any.unwrap_or(0));
        first = Some(first.map_or(part, |first: usize| return first.min(part)));
    }
    let part = first.unwrap_or(0);
    parts.insert(key.to_string(), part);
    return part;
}

/// The part in which a need can be met: that of its last item in story order,
/// or, where some are enough, of the one that makes them enough.
fn part_of_need<'s>(story: &'s Story, need: &'s Need, parts: &mut BTreeMap<String, usize>, asked: &mut BTreeSet<&'s str>) -> usize
{
    let mut of: Vec<usize> = need
        .of
        .iter()
        .map(|key| {
            return match story.event(key)
            {
                // An event is decided in the story, too.
                Some(event) => event.decided_in.iter().map(|key| return opening_part(story, key, parts, asked)).min().unwrap_or(0),
                None => opening_part(story, key, parts, asked),
            };
        })
        .collect();
    of.sort_unstable();
    return need.done.checked_sub(1).and_then(|last| return of.get(last).copied()).unwrap_or(0);
}
