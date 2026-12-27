//! A checklist written to a file, to read, sort or tick somewhere else. The
//! caller chooses the items and their groups; this writes what it is given.

mod csv;
mod html;
mod markdown;

use crate::capabilities::package_store::{PackageOutcome, platform_packages};
use crate::prelude::*;
use super::known_places::KnownPlace;
use super::report::ProgressReport;
use super::schema::ProgressLayout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat
{
    Markdown,
    Csv,
    Html,
}

impl ExportFormat
{
    /// The format a file's name asks for.
    pub(crate) fn of_file(path: &Path) -> Result<Self, AppError>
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
pub(crate) struct ExportedItem
{
    pub(crate) category_id: String,
    pub(crate) category: String,
    pub(crate) id: String,
    pub(crate) name: String,
    /// `None` when the save does not record it.
    pub(crate) is_done: Option<bool>,
    pub(crate) place: Option<KnownPlace>,
    /// Whether the game's own 100% needs it; `None` when the package does not say.
    pub(crate) is_needed: Option<bool>,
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

    fn distance(&self) -> Option<f64>
    {
        return self.place.as_ref()?.distance;
    }

    /// What stands beside the name under `heading`, which says one part already.
    fn remarks(&self, heading: &str) -> Vec<String>
    {
        let mut remarks = Vec::new();
        if self.category != heading
        {
            remarks.push(self.category.clone());
        }
        if let Some(district) = self.district().filter(|district| return *district != heading && !self.name.contains(*district))
        {
            remarks.push(district.to_string());
        }
        if let Some(distance) = self.distance()
        {
            remarks.push(format!("{distance:.0} away"));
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
pub(crate) struct ExportedGroup
{
    pub(crate) name: String,
    pub(crate) done: usize,
    pub(crate) total: usize,
    pub(crate) items: Vec<ExportedItem>,
}

#[derive(Clone, Debug)]
pub(crate) struct ExportedChecklist
{
    /// The package the checklist is from. A page keeps its ticks by it, so they
    /// are still there on a newer page of the same game.
    pub(crate) package: String,
    pub(crate) title: String,
    /// What the file was made from and what it lists, line by line.
    pub(crate) notes: Vec<String>,
    pub(crate) groups: Vec<ExportedGroup>,
}

impl ExportedChecklist
{
    /// An empty checklist of a save, with its figures as notes.
    pub(crate) fn headed(progress: &ProgressLayout, report: &ProgressReport, save_name: &str) -> Self
    {
        let package = report.package.as_ref().map(|package| return package.id.clone()).unwrap_or_default();
        let done: usize = report.categories.iter().map(|category| return category.done).sum();
        let total: usize = report.categories.iter().map(|category| return category.total).sum();
        let mut notes = vec![format!("Save: {save_name}")];
        if let Some(percent) = report.game_percent_text()
        {
            notes.push(format!("The game says {percent}%"));
        }
        if let Some(needed) = progress.needed_in_all(report)
        {
            notes.push(format!("What the game counts: {} of {} ({:.2}%)", needed.done, needed.total, needed.percent()));
        }
        notes.push(format!("The whole checklist: {done} of {total} items ({:.2}%)", report.true_percent_by_item));
        return Self { title: format!("{} checklist", game_name(&package)), package, notes, groups: Vec::new() };
    }

    /// List every category with all of its items, or with `only_needed` those
    /// the game's own 100% needs.
    pub(crate) fn list_categories(
        &mut self,
        progress: &ProgressLayout,
        report: &ProgressReport,
        places: &[Vec<Option<KnownPlace>>],
        only_needed: bool,
    )
    {
        let tells_needed = progress.tells_needed();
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

    /// The notes a reader sees, with one on the distances when there are any.
    fn notes_to_read(&self) -> impl Iterator<Item = &str>
    {
        let mut items = self.groups.iter().flat_map(|group| return group.items.iter());
        let distances = items.any(|item| return item.distance().is_some());
        let on_distances = distances.then_some("Distances are from where the player saved, in the game's own units");
        return self.notes.iter().map(String::as_str).chain(on_distances);
    }

    pub(crate) fn render(&self, format: ExportFormat) -> String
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
    pub(crate) fn write(&self, path: &Path) -> Result<usize, AppError>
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
