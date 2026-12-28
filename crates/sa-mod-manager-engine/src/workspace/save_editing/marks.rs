//! Marking items of a checklist in a save.

use crate::adapter_codecs::own_words;
use crate::capabilities::progress::ItemMark;


use crate::prelude::{AppError, Path};

use crate::workspace::save_write::OpenedSave;




use super::edit::{LayoutEditReport, LayoutPatchOptions, LayoutPatchRequest, check_layout_edit, edit_layout_save, shortened};
use super::route::{SaveRoute, load_route};

/// The items to mark in one save.
#[derive(Clone, Copy, Default)]
pub struct WantedMarks<'m>
{
    /// Without one of these, nothing is written.
    pub required: &'m [ItemMark],
    /// These are marked as far as the save allows it, and the report names the rest.
    pub fitting: &'m [ItemMark],
    /// Known already not to fit, each with its reason; told in the notes.
    pub left: &'m [(ItemMark, String)],
}

/// A save with its items marked.
pub struct MarkedSave
{
    pub report: LayoutEditReport,
    /// How many items were marked.
    pub count: usize,
}

/// Mark items of the checklist in one save. `game` is the folder of the game
/// it belongs to.
pub fn mark_items(
    opened: OpenedSave<'_>,
    game: Option<&Path>,
    wanted: WantedMarks<'_>,
    options: LayoutPatchOptions,
) -> Result<MarkedSave, AppError>
{
    let route = route_of(&opened, game)?;
    let chosen = marks_that_fit(&opened, &route, wanted)?;
    let request = LayoutPatchRequest { opened, route: &route, edits: &[], marks: &chosen.marks, options };
    let mut report = edit_layout_save(&request)?;
    report.notes.extend(chosen.refused);
    return Ok(MarkedSave { report, count: chosen.marks.len() });
}

/// The marks a save takes together, and why it does not take the others.
pub struct FittingMarks
{
    pub marks: Vec<ItemMark>,
    /// One sentence for each reason.
    pub refused: Vec<String>,
}

pub fn marks_that_fit(opened: &OpenedSave<'_>, route: &SaveRoute, wanted: WantedMarks<'_>) -> Result<FittingMarks, AppError>
{
    let chosen = MarksThatFit::choose(opened, route, wanted)?;
    let refused = chosen.refusals_in_words();
    return Ok(FittingMarks { marks: chosen.marks, refused });
}

/// The marks a save takes together, and why it does not take the others. Only
/// the attempt shows it: a codec keeps rules that no field of the save tells.
struct MarksThatFit<'s>
{
    opened: &'s OpenedSave<'s>,
    route: &'s SaveRoute,
    marks: Vec<ItemMark>,
    refused: Vec<(ItemMark, String)>,
}

impl<'s> MarksThatFit<'s>
{
    fn choose(opened: &'s OpenedSave<'s>, route: &'s SaveRoute, wanted: WantedMarks<'_>) -> Result<Self, AppError>
    {
        let mut chosen = Self { opened, route, marks: wanted.required.to_vec(), refused: wanted.left.to_vec() };
        if wanted.fitting.is_empty()
        {
            return Ok(chosen);
        }
        chosen.marks.extend_from_slice(wanted.fitting);
        let Err(whole) = chosen.attempt() else
        {
            return Ok(chosen);
        };
        chosen.marks.truncate(wanted.required.len());
        // What stands in the way of every mark is told once and not item by item.
        chosen.attempt()?;
        chosen.add(wanted.fitting);
        return match (chosen.marks.is_empty(), chosen.refused.get(wanted.left.len()))
        {
            (true, Some((_, reason))) => Err(AppError::Usage(reason.clone())),
            (true, None) => Err(whole),
            (false, _) => Ok(chosen),
        };
    }

    fn attempt(&self) -> Result<(), AppError>
    {
        return check_layout_edit(self.route, self.opened, &self.marks);
    }

    /// Add as many of the marks as fit with the ones before, halving what is
    /// refused until the items at fault are found.
    fn add(&mut self, marks: &[ItemMark])
    {
        let before = self.marks.len();
        self.marks.extend_from_slice(marks);
        let Err(error) = self.attempt() else
        {
            return;
        };
        self.marks.truncate(before);
        if let [mark] = marks
        {
            self.refused.push((mark.clone(), own_words(&error)));
            return;
        }
        let (first, second) = marks.split_at(marks.len().div_euclid(2));
        self.add(first);
        self.add(second);
    }

    /// One note for each reason.
    fn refusals_in_words(&self) -> Vec<String>
    {
        let mut by_reason: Vec<(&str, Vec<String>)> = Vec::new();
        for (mark, reason) in &self.refused
        {
            let name = format!("{}:{}", mark.category, mark.item);
            match by_reason.iter_mut().find(|(known, _)| return known == reason)
            {
                Some((_, names)) => names.push(name),
                None => by_reason.push((reason, vec![name])),
            }
        }
        return by_reason
            .into_iter()
            .map(|(reason, names)| {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                return format!("left as it is: {} ({reason})", shortened(&names));
            })
            .collect();
    }
}

pub fn route_of(opened: &OpenedSave<'_>, game: Option<&Path>) -> Result<SaveRoute, AppError>
{
    return load_route(opened.path, opened.bytes, game)?.ok_or_else(|| {
        return AppError::Usage(format!("no loaded package describes {}", opened.place()));
    });
}
