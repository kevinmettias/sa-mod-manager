//! Which of several changes cannot be made, so that each is told by its own reason
//! and the rest can still be looked at.

use crate::adapter_codecs::own_words;
use crate::capabilities::progress::{ChangeFinding, FindingLevel, ItemMark};
use crate::prelude::{AppError, BTreeMap};
use crate::reporting::as_sentence;
use super::super::display::sheet_of_save;
use super::super::edit::SaveToChange;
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
    /// The save to try the changes on, where its layout is all that they need.
    save: Option<&'r SaveToChange<'r>>,
    /// Whether an attempt makes the whole file, which takes a second where the game
    /// packs its saves.
    is_to_the_file: bool,
    good: Vec<Asked>,
    bad: Vec<(Asked, String)>,
}

impl<'r, 'a> Sorting<'r, 'a>
{
    /// Sort what was asked for. Nothing is sorted when the save itself stands in the
    /// way of every change, which is told once.
    fn of(request: &'r ChangeRequest<'a>, save: Option<&'r SaveToChange<'r>>, is_to_the_file: bool, asked: &[Asked]) -> Self
    {
        let mut sorting = Self { request, save, is_to_the_file, good: Vec::new(), bad: Vec::new() };
        if request.route.is_none() || sorting.attempt().is_ok()
        {
            let sound = sorting.set_aside_faulty_edits(asked);
            sorting.add(&sound);
        }
        return sorting;
    }

    fn attempt(&self) -> Result<(), AppError>
    {
        let (edits, marks) = apart(&self.good);
        return match self.save
        {
            Some(save) if self.is_to_the_file => save.apply(&edits, &marks).map(drop),
            Some(save) => save.change(&edits, &marks).map(drop),
            None => self.request.apply(&edits, &marks).map(drop),
        };
    }

    /// Put the edits that are wrong whatever goes with them among the bad ones, and
    /// return the rest.
    fn set_aside_faulty_edits(&mut self, asked: &[Asked]) -> Vec<Asked>
    {
        let Some(save) = self.save else
        {
            return asked.to_vec();
        };
        let mut faults = save.faults_of(&apart(asked).0).into_iter();
        let mut sound = Vec::new();
        for change in asked
        {
            let fault = if matches!(change, Asked::Edit(_)) { faults.next().flatten() } else { None };
            match fault
            {
                Some(error) => self.bad.push((change.clone(), own_words(&error))),
                None => sound.push(change.clone()),
            }
        }
        return sound;
    }

    /// The plan of the changes that can be made; `None` when they cannot be made
    /// together after all.
    fn plan_of_good(&self) -> Option<ChangePlan>
    {
        if self.good.is_empty()
        {
            return Some(ChangePlan::default());
        }
        let (edits, marks) = apart(&self.good);
        return ChangePlan::of(&ChangeRequest { edits: &edits, marks: &marks, ..*self.request }).ok();
    }

    /// Add as many as can be made with the ones before, halving what is refused
    /// until those at fault are found.
    fn add(&mut self, changes: &[Asked])
    {
        if changes.is_empty()
        {
            return;
        }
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

/// What the package calls the values to set and the items to mark, by the ids of
/// their changes.
fn names_of(request: &ChangeRequest<'_>) -> BTreeMap<String, String>
{
    let mut names = BTreeMap::new();
    let Some((route, annotated)) = request.route.and_then(|route| return Some((route, route.interpret(request.opened.bytes).ok()?))) else
    {
        return names;
    };
    if let Some(sheet) = sheet_of_save(route, &annotated)
    {
        let edited = request.edits.iter().filter_map(|(address, _)| return Some((address.clone(), sheet.called(address)?)));
        names.extend(edited);
    }
    if request.marks.is_empty()
    {
        return names;
    }
    let categories = route.progress_of(&annotated).ok().flatten().map(|progress| return progress.categories).unwrap_or_default();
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
    let of_item = reason.strip_prefix(name).and_then(|rest| {
        return rest.strip_prefix(" cannot be marked: ").or_else(|| return rest.strip_prefix(" cannot be taken back: "));
    });
    // "field `player.cash` takes at most ...": the name above says which one.
    let of_limit = || {
        let (_, rest) = reason.strip_prefix("field `")?.split_once("` ")?;
        return Some(rest).filter(|rest| return rest.starts_with("takes at "));
    };
    return as_sentence(of_item.or_else(of_limit).unwrap_or(reason));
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
    // The game's own codec edits its fields in the file and not in decoded bytes.
    let is_by_layout = request.codec.is_none() || request.edits.is_empty();
    let save = request.route.filter(|_| return is_by_layout).and_then(|route| return SaveToChange::read(route, &request.opened).ok());
    let mut sorting = Sorting::of(request, save.as_ref(), false, &asked);
    let mut plan = sorting.plan_of_good();
    if plan.is_none() && save.is_some()
    {
        // What is wrong shows only in the finished file.
        sorting = Sorting::of(request, save.as_ref(), true, &asked);
        plan = sorting.plan_of_good();
    }
    let mut plan = plan.unwrap_or_default();
    plan.edited = None;
    let names = names_of(request);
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
