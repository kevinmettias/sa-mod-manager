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

    fn sets(&self, field: &str) -> bool
    {
        return matches!(self, Self::Edit((address, _)) if address == field);
    }
}

/// How far an attempt goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Depth
{
    /// Whether the save, or the game's codec, takes the values.
    Values,
    /// All the way to the finished file, which takes a second where the game packs its
    /// saves, and half of one where a codec edits them.
    File,
}

/// The changes that can be made together, and why the others cannot.
struct Sorting<'r, 'a>
{
    request: &'r ChangeRequest<'a>,
    /// The save to try the changes on, where its layout is all that they need.
    save: Option<&'r SaveToChange<'r>>,
    depth: Depth,
    good: Vec<Asked>,
    bad: Vec<(Asked, String)>,
}

impl<'r, 'a> Sorting<'r, 'a>
{
    /// Sort what was asked for. Nothing is sorted when the save itself stands in the
    /// way of every change, which is told once.
    fn of(request: &'r ChangeRequest<'a>, save: Option<&'r SaveToChange<'r>>, asked: &[Asked]) -> Self
    {
        let mut sorting = Self { request, save, depth: Depth::Values, good: Vec::new(), bad: Vec::new() };
        if request.route.is_none() || sorting.check_the_save().is_ok()
        {
            let sound = sorting.set_aside_faulty_edits(asked);
            sorting.add(&sound);
            sorting.set_aside_beyond_limits();
        }
        return sorting;
    }

    /// Whether anything at all can be changed in the save.
    fn check_the_save(&self) -> Result<(), AppError>
    {
        return match self.request.codec.filter(|_| return !self.request.edits.is_empty())
        {
            Some(codec) => codec.require_whole(&self.request.opened),
            None => self.attempt(),
        };
    }

    /// Sort what is left once more, by whether the finished file can be made with it.
    fn go_to_the_file(&mut self)
    {
        self.depth = Depth::File;
        let left = std::mem::take(&mut self.good);
        self.add(&left);
    }

    fn attempt(&self) -> Result<(), AppError>
    {
        let (edits, marks) = apart(&self.good);
        if let Some(save) = self.save
        {
            return match self.depth
            {
                Depth::Values => save.change(&edits, &marks).map(drop),
                Depth::File => save.apply(&edits, &marks).map(drop),
            };
        }
        let is_for_the_codec = self.depth == Depth::Values && marks.is_empty() && !edits.is_empty();
        if let Some(codec) = self.request.codec.filter(|_| return is_for_the_codec)
        {
            return codec.edited(&self.request.opened, &edits).map(drop);
        }
        return self.request.apply(&edits, &marks).map(drop);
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

    /// Put the edits that a codec takes and the package does not among the bad ones, all
    /// from one edited save.
    fn set_aside_beyond_limits(&mut self)
    {
        let (edits, _) = apart(&self.good);
        let request = ChangeRequest { edits: &edits, ..*self.request };
        for (address, error) in request.limits_broken().unwrap_or_default()
        {
            // Of two values for one field the last one stands in the save.
            if let Some(at) = self.good.iter().rposition(|change| return change.sets(&address))
            {
                self.bad.push((self.good.remove(at), own_words(&error)));
            }
        }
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

    /// Add as many as can be made with the ones before. Says whether these are all.
    fn add(&mut self, changes: &[Asked]) -> bool
    {
        if changes.is_empty()
        {
            return true;
        }
        let before = self.good.len();
        self.good.extend_from_slice(changes);
        let Err(error) = self.attempt() else
        {
            return true;
        };
        self.good.truncate(before);
        self.add_some_of(changes, &error);
        return false;
    }

    /// Halve changes that were refused together, after the ones before, until those at
    /// fault are found.
    fn add_some_of(&mut self, changes: &[Asked], error: &AppError)
    {
        if let [change] = changes
        {
            self.bad.push((change.clone(), own_words(error)));
            return;
        }
        let (first, second) = changes.split_at(changes.len().div_euclid(2));
        if self.add(first)
        {
            // With the whole first half before it, the second is what was just refused.
            self.add_some_of(second, error);
        }
        else
        {
            self.add(second);
        }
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
    let mut sorting = Sorting::of(request, save.as_ref(), &asked);
    let mut plan = sorting.plan_of_good();
    if plan.is_none()
    {
        // What is wrong shows only in the finished file.
        sorting.go_to_the_file();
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
