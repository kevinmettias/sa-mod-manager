//! Which of several changes cannot be made, so that each is told by its own reason
//! and the rest can still be looked at.

use crate::adapter_codecs::own_words;
use crate::capabilities::progress::{ChangeFinding, FindingLevel, ItemMark};
use crate::prelude::{AppError, BTreeMap};
use super::{ChangePlan, ChangeRequest, against_the_save};

/// One change the user asked for.
#[derive(Clone)]
enum Asked
{
    Edit((String, String)),
    Mark(ItemMark),
}

impl Asked
{
    fn id(&self) -> String
    {
        return match self
        {
            Self::Edit((address, _)) => address.clone(),
            Self::Mark(mark) => format!("{}/{}", mark.category, mark.item),
        };
    }
}

/// The changes that can be made together, and why the others cannot.
struct Sorting<'r, 'a>
{
    request: &'r ChangeRequest<'a>,
    good: Vec<Asked>,
    bad: Vec<(Asked, String)>,
}

impl Sorting<'_, '_>
{
    fn attempt(&self) -> Result<(), AppError>
    {
        let (edits, marks) = apart(&self.good);
        return self.request.apply(&edits, &marks).map(drop);
    }

    /// Add as many as can be made with the ones before, halving what is refused
    /// until those at fault are found.
    fn add(&mut self, changes: &[Asked])
    {
        let before = self.good.len();
        self.good.extend_from_slice(changes);
        let Err(error) = self.attempt() else
        {
            return;
        };
        self.good.truncate(before);
        if let [change] = changes
        {
            self.bad.push((change.clone(), own_words(&error)));
            return;
        }
        let (first, second) = changes.split_at(changes.len().div_euclid(2));
        self.add(first);
        self.add(second);
    }
}

fn apart(changes: &[Asked]) -> (Vec<(String, String)>, Vec<ItemMark>)
{
    let (mut edits, mut marks) = (Vec::new(), Vec::new());
    for change in changes
    {
        match change
        {
            Asked::Edit(edit) => edits.push(edit.clone()),
            Asked::Mark(mark) => marks.push(mark.clone()),
        }
    }
    return (edits, marks);
}

/// What the checklist calls the items to mark, by the ids of their changes.
fn item_names(request: &ChangeRequest<'_>) -> BTreeMap<String, String>
{
    let mut names = BTreeMap::new();
    let Some(route) = request.route.filter(|_| return !request.marks.is_empty()) else
    {
        return names;
    };
    let progress = route.interpret(request.opened.bytes).and_then(|annotated| return route.progress_of(&annotated));
    let categories = progress.ok().flatten().map(|progress| return progress.categories).unwrap_or_default();
    for mark in request.marks
    {
        let category = categories.iter().find(|category| return category.id == mark.category);
        let item = category.and_then(|category| return category.items.iter().find(|item| return item.id == mark.item));
        if let Some((category, item)) = category.zip(item)
        {
            names.insert(Asked::Mark(mark.clone()).id(), format!("{}: {}", category.name, item.name));
        }
    }
    return names;
}

/// Why a change cannot be made, as a sentence below its name.
fn reason_below(name: &str, reason: &str) -> String
{
    let reason = reason.strip_prefix(name).and_then(|rest| return rest.strip_prefix(" cannot be marked: ")).unwrap_or(reason);
    let mut letters = reason.trim_end_matches('.').chars();
    let first: String = letters.next().map(|first| return first.to_uppercase().collect()).unwrap_or_default();
    return format!("{first}{}.", letters.as_str());
}

/// The plan of a request of which something cannot be made; `whole` is why.
pub(super) fn plan_without_faults(request: &ChangeRequest<'_>, whole: &AppError) -> Result<ChangePlan, AppError>
{
    let asked: Vec<Asked> = request
        .edits
        .iter()
        .cloned()
        .map(Asked::Edit)
        .chain(request.marks.iter().cloned().map(Asked::Mark))
        .collect();
    let mut sorting = Sorting { request, good: Vec::new(), bad: Vec::new() };
    // What stands in the way of every change is told once.
    let is_the_save_itself = request.route.is_some() && sorting.attempt().is_err();
    if !is_the_save_itself
    {
        sorting.add(&asked);
    }
    let (edits, marks) = apart(&sorting.good);
    let rest = ChangeRequest { edits: &edits, marks: &marks, ..*request };
    let mut plan = ChangePlan::of(&rest)
        .unwrap_or_else(|_| return ChangePlan { fields: Vec::new(), items: Vec::new(), findings: Vec::new(), notes: Vec::new(), edited: None });
    plan.edited = None;
    let names = item_names(request);
    let mut stops: Vec<ChangeFinding> = sorting
        .bad
        .iter()
        .map(|(change, reason)| {
            let id = change.id();
            let what = names.get(&id).cloned().unwrap_or_else(|| return id.clone());
            return ChangeFinding { level: FindingLevel::Stops, why: vec![reason_below(&what, reason)], id, what };
        })
        .collect();
    if stops.is_empty()
    {
        stops.push(against_the_save(reason_below("", &own_words(whole))));
    }
    stops.append(&mut plan.findings);
    plan.findings = stops;
    return Ok(plan);
}
