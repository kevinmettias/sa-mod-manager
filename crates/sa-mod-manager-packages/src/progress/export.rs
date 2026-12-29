//! A checklist written to a file, to read, sort or tick somewhere else. The
//! caller chooses the items and their groups; this writes what it is given.

mod csv;
mod html;
mod markdown;

use crate::package_store::{PackageOutcome, platform_packages};
use crate::prelude::*;
use sa_mod_manager_foundation::atomic::write_text_atomic;
use super::known_places::KnownPlace;
use std::borrow::Cow;
use super::report::ProgressReport;
use super::schema::ProgressLayout;
use super::story::ItemStanding;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat
{
    Markdown,
    Csv,
    Html,
}

impl ExportFormat
{
    /// The format a file's name asks for.
    pub fn of_file(path: &Path) -> Result<Self, AppError>
    {
        let extension = path.extension().map(|extension| return extension.to_string_lossy().to_lowercase());
        return match extension.as_deref()
        {
            Some("md" | "markdown") => Ok(Self::Markdown),
            Some("csv") => Ok(Self::Csv),
            Some("html" | "htm") => Ok(Self::Html),
            _ => Err(AppError::Usage(format!("the checklist is written as .md, .csv or .html, not as {}", path.display()))),
        };
    }
}

/// One item as it is written.
#[derive(Clone, Debug)]
pub struct ExportedItem
{
    pub category_id: String,
    pub category: String,
    pub id: String,
    pub name: String,
    /// `None` when the save does not record it.
    pub is_done: Option<bool>,
    pub place: Option<KnownPlace>,
    /// Whether the game's own 100% needs it; `None` when the package does not say.
    pub is_needed: Option<bool>,
    /// When it can be done; `None` when it is done or the package does not say.
    pub standing: Option<ItemStanding>,
}

impl ExportedItem
{
    fn state(&self) -> &'static str
    {
        return match self.is_done
        {
            Some(true) => "done",
            Some(false) => "missing",
            None => "not recorded",
        };
    }

    fn district(&self) -> Option<&str>
    {
        return self.place.as_ref()?.area.as_deref();
    }

    /// The district that stands beside a name which does not have it: `near Union Square`
    /// for what lies outside every one.
    fn district_beside_name(&self) -> Option<String>
    {
        let place = self.place.as_ref()?;
        return place.district_in_words().filter(|_| return !place.district().is_some_and(|district| return self.name.contains(district))).map(Cow::into_owned);
    }

    fn distance(&self) -> Option<f64>
    {
        return self.place.as_ref()?.distance;
    }

    /// The package's advice on an item that is left.
    fn advice(&self) -> Option<String>
    {
        return self.standing.as_ref().and_then(ItemStanding::advice);
    }

    /// What stands beside the name under `heading`, which says one part already.
    fn remarks(&self, heading: &str) -> Vec<String>
    {
        let mut remarks = Vec::new();
        if self.category != heading
        {
            remarks.push(self.category.clone());
        }
        remarks.extend(self.district_beside_name().filter(|district| return district != heading));
        if let Some(distance) = self.distance()
        {
            let whom = self.place.as_ref().and_then(|place| return place.near.as_ref()).map(|name| return format!(" from {name}"));
            remarks.push(format!("{distance:.0} away{}", whom.unwrap_or_default()));
        }
        if let Some(when) = self.standing.as_ref().and_then(ItemStanding::hint)
        {
            remarks.push(when);
        }
        if self.is_done.is_none()
        {
            remarks.push("not recorded in the save".to_string());
        }
        return remarks;
    }
}

/// The items under one heading. The figures are of the whole group, also when
/// only some of its items are listed.
#[derive(Clone, Debug)]
pub struct ExportedGroup
{
    pub name: String,
    pub done: usize,
    pub total: usize,
    pub items: Vec<ExportedItem>,
}

#[derive(Clone, Debug)]
pub struct ExportedChecklist
{
    /// The package the checklist is from. A page keeps its ticks by it, so they
    /// are still there on a newer page of the same game.
    pub package: String,
    pub title: String,
    /// What the file was made from and what it lists, line by line.
    pub notes: Vec<String>,
    pub groups: Vec<ExportedGroup>,
}

impl ExportedChecklist
{
    /// An empty checklist of a save, with its figures as notes.
    pub fn headed(progress: &ProgressLayout, report: &ProgressReport, save_name: &str) -> Self
    {
        let package = report.package.as_ref().map(|package| return package.id.clone()).unwrap_or_default();
        let done: usize = report.categories.iter().map(|category| return category.done).sum();
        let total: usize = report.categories.iter().map(|category| return category.total).sum();
        let mut notes = vec![format!("Save: {save_name}")];
        if let Some(percent) = report.game_percent_text()
        {
            notes.push(format!("The game's percentage: {percent}%"));
        }
        if let Some(needed) = progress.needed_in_all(report)
        {
            notes.push(format!("What the game counts: {} of {} ({:.2}%)", needed.done, needed.total, needed.percent()));
        }
        if let Some(steps) = progress.best_gains_in_words(report)
        {
            notes.push(format!("Adds the most to the game's percentage now: {steps}"));
        }
        notes.push(format!("The whole checklist: {done} of {total} items ({:.2}%)", report.true_percent_by_item));
        return Self { title: format!("{} checklist", game_name(&package)), package, notes, groups: Vec::new() };
    }

    /// List every category with all of its items, or with `only_needed` those
    /// the game's own 100% needs.
    pub fn list_categories(
        &mut self,
        progress: &ProgressLayout,
        report: &ProgressReport,
        places: &[Vec<Option<KnownPlace>>],
        only_needed: bool,
    )
    {
        let tells_needed = progress.tells_needed();
        let story = report.story.as_ref();
        for (at, (category, report)) in progress.categories.iter().zip(&report.categories).enumerate()
        {
            let needed = category.needed_part(report);
            if only_needed && needed.is_none()
            {
                continue;
            }
            let needed_items = category.needed_items(report);
            let items = category.items.iter().zip(needed_items).enumerate().filter_map(|(index, (item, is_needed))| {
                let is_listed = category.is_listed(report, &item.id) && (is_needed || !only_needed);
                return is_listed.then(|| {
                    return ExportedItem {
                        category_id: category.id.clone(),
                        category: category.name.clone(),
                        id: item.id.clone(),
                        name: item.name.clone(),
                        is_done: report.item_states.get(index).copied().flatten(),
                        place: places.get(at).and_then(|places| return places.get(index).cloned()).flatten(),
                        is_needed: tells_needed.then_some(is_needed),
                        standing: story.and_then(|story| return story.of(&category.id, &item.id)).cloned(),
                    };
                });
            });
            let (done, total) = match needed.filter(|_| return only_needed)
            {
                Some(part) => (part.done, part.total),
                None => (report.done, report.total),
            };
            self.groups.push(ExportedGroup { name: category.name.clone(), done, total, items: items.collect() });
        }
    }

    /// Leave out what is done and what cannot be done at this point of the story.
    pub fn keep_what_can_be_done(&mut self)
    {
        for group in &mut self.groups
        {
            group.items.retain(|item| {
                let is_shut = item.standing.as_ref().is_some_and(|standing| return standing.availability.is_shut());
                return item.is_done != Some(true) && !is_shut;
            });
        }
        self.groups.retain(|group| return !group.items.is_empty());
    }

    /// The notes a reader sees, with one on the distances when there are any.
    fn notes_to_read(&self) -> impl Iterator<Item = &str>
    {
        let mut items = self.groups.iter().flat_map(|group| return group.items.iter());
        let distances = items.any(|item| return item.distance().is_some());
        let on_distances = distances.then_some("Distances are from where the player was, in the game's own units");
        return self.notes.iter().map(String::as_str).chain(on_distances);
    }

    pub fn render(&self, format: ExportFormat) -> String
    {
        return match format
        {
            ExportFormat::Markdown => self::markdown::render(self),
            ExportFormat::Csv => self::csv::render(self),
            ExportFormat::Html => self::html::render(self),
        };
    }

    /// Write it in the format the file's name asks for. Returns how many items
    /// were written.
    pub fn write(&self, path: &Path) -> Result<usize, AppError>
    {
        let format = ExportFormat::of_file(path)?;
        write_text_atomic(path, &self.render(format))?;
        return Ok(self.groups.iter().map(|group| return group.items.len()).sum());
    }
}

/// What a package calls its game, or its id when it gives no name.
fn game_name(package: &str) -> String
{
    let packages = platform_packages();
    let record = packages.as_ref().and_then(|packages| {
        return packages.records().iter().find(|record| return record.id == package);
    });
    let name = record.and_then(|record| match &record.outcome
    {
        PackageOutcome::Loaded(package) => package.metadata.as_ref().and_then(|metadata| return metadata.name.clone()),
        _ => None,
    });
    return name.unwrap_or_else(|| return package.to_string());
}

#[cfg(test)]
mod tests;
