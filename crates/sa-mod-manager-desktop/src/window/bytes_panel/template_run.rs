//! A template run over the open file: the tree of fields it found, and which part of it is unfolded.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use eframe::egui;
use crate::byte_editing::source::{ByteSource, FileBytes};
use crate::byte_templates::{Outcome, RunOptions};
use crate::prelude::AppError;
use crate::workspace::byte_files::HeldBytes;
use crate::workspace::file_templates::{KnownTemplate, find_template, fitting_templates, read_template};
use super::{BytesPanelState, OpenBytes};
use super::super::own_thread::Job;

/// More fields than this are of no use in a list, and take the room of a large file.
const MOST_FIELDS: usize = 100_000;
const MOST_STEPS: u64 = 40_000_000;
/// The content is copied for the thread up to this size. Of a larger file it reads what is on the disk.
const MOST_COPIED: u64 = 128 * 1024 * 1024;

/// One field in the list.
#[derive(Clone, Debug)]
pub(crate) struct TemplateRow
{
    pub(crate) depth: usize,
    pub(crate) name: String,
    pub(crate) type_name: String,
    pub(crate) at: u64,
    pub(crate) length: u64,
    pub(crate) value: String,
    pub(crate) comment: String,
    pub(crate) color: Option<[u8; 3]>,
    pub(crate) has_children: bool,
}

/// What a template found.
#[derive(Clone, Debug, Default)]
pub(crate) struct TemplateRun
{
    pub(crate) name: String,
    pub(crate) rows: Vec<TemplateRow>,
    /// The rows that are listed: those whose parents are all unfolded.
    pub(crate) listed: Vec<usize>,
    unfolded: BTreeSet<usize>,
    /// What the template said, and why it stopped, when it did.
    pub(crate) messages: Vec<String>,
    pub(crate) fault: Option<String>,
}

impl TemplateRun
{
    fn of(name: String, outcome: &Outcome, source: &dyn ByteSource) -> Self
    {
        let rows = outcome.walk().filter(|walked| return !walked.field.is_hidden).map(|walked| {
            let field = walked.field;
            return TemplateRow {
                depth: walked.depth,
                name: field.name.clone(),
                type_name: field.type_name.clone(),
                at: field.at,
                length: field.length,
                value: field.shown_value(source),
                comment: field.comment.clone().unwrap_or_default(),
                color: field.color,
                has_children: field.children.iter().any(|child| return !child.is_hidden),
            };
        });
        let outputs = outcome.outputs.iter().map(|(name, value)| return format!("{name} = {value}"));
        let mut run = Self {
            name,
            rows: rows.collect(),
            messages: outcome.messages.iter().map(|message| return message.text.clone()).chain(outputs).collect(),
            fault: outcome.fault.as_ref().map(ToString::to_string),
            ..Self::default()
        };
        // A file is often one structure as a whole, which says little while it is folded.
        if run.rows.iter().filter(|row| return row.depth == 0).count() == 1
        {
            run.unfolded.insert(0);
        }
        run.list();
        return run;
    }

    fn list(&mut self)
    {
        self.listed.clear();
        let mut deepest = 0;
        for (index, row) in self.rows.iter().enumerate()
        {
            if row.depth > deepest
            {
                continue;
            }
            self.listed.push(index);
            deepest = if self.unfolded.contains(&index) { row.depth.saturating_add(1) } else { row.depth };
        }
    }

    pub(crate) fn is_unfolded(&self, index: usize) -> bool
    {
        return self.unfolded.contains(&index);
    }

    pub(crate) fn fold_or_unfold(&mut self, index: usize)
    {
        if !self.unfolded.remove(&index)
        {
            self.unfolded.insert(index);
        }
        self.list();
    }

    /// The fields without others in them that are in this stretch, with the colour the template gives them.
    pub(crate) fn fields_in(&self, stretch: &std::ops::Range<u64>) -> Vec<(std::ops::Range<u64>, Option<[u8; 3]>)>
    {
        let fields = self.rows.iter().filter(|row| return !row.has_children && row.at < stretch.end);
        let places = fields.map(|row| return (row.at..row.at.saturating_add(row.length), row.color));
        return places.filter(|(place, _)| return place.end > stretch.start).collect();
    }
}

/// The templates of the page: which fit the open file, and the one that was run.
#[derive(Default)]
pub(crate) struct TemplatesOfFile
{
    looking: Option<Job<Vec<KnownTemplate>>>,
    /// Nothing until somebody asked for them.
    pub(crate) fitting: Option<Vec<KnownTemplate>>,
    running: Option<Job<TemplateRun>>,
    pub(crate) run: Option<TemplateRun>,
    /// The template that was run last, to run it again after a change.
    pub(crate) last: Option<PathBuf>,
}

impl TemplatesOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.looking.is_some() || self.running.is_some();
    }
}

/// The bytes of the open file as they are now, for a thread to read.
pub(super) fn content(open: &OpenBytes) -> Result<HeldBytes, AppError>
{
    let document = &open.file.document;
    if document.end() <= MOST_COPIED
    {
        return Ok(HeldBytes::Memory(document.bytes_up_to(0, usize::try_from(document.end()).unwrap_or(usize::MAX))));
    }
    return Ok(HeldBytes::File(FileBytes::open(open.file.path())?));
}

impl BytesPanelState
{
    /// Take in what a thread found, and look for templates that fit when nobody did yet.
    pub(crate) fn follow_templates(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let templates = &mut self.templates;
        if templates.fitting.is_none() && templates.looking.is_none()
        {
            let source = content(open)?;
            templates.looking = Some(Job::begin(context, move |_| return Ok(fitting_templates(&source))));
        }
        if let Some(done) = templates.looking.as_ref().and_then(Job::take)
        {
            templates.looking = None;
            templates.fitting = Some(done?);
        }
        if let Some(done) = templates.running.as_ref().and_then(Job::take)
        {
            templates.running = None;
            templates.run = Some(done?);
        }
        return Ok(());
    }

    /// Run the template that this names, a file or one that is known.
    pub(crate) fn run_template(&mut self, context: &egui::Context, template: &Path) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let path = find_template(&template.to_string_lossy())?;
        let source = content(open)?;
        self.templates.last = Some(path.clone());
        self.templates.run = None;
        self.templates.running = Some(Job::begin(context, move |_| {
            let template = read_template(&path)?;
            let options = RunOptions { most_fields: MOST_FIELDS, most_steps: MOST_STEPS, ..RunOptions::default() };
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            return Ok(TemplateRun::of(name, &template.run(&source, &options), &source));
        }));
        return Ok(());
    }
}

#[cfg(test)]
mod tests
{
    use crate::byte_templates::{Dialect, NoIncludes, Template};
    use super::*;

    fn run(text: &str, bytes: Vec<u8>) -> TemplateRun
    {
        let template = Template::parse(text, Dialect::Pattern, &NoIncludes).expect("a template");
        return TemplateRun::of("made-up".to_string(), &template.run(&bytes, &RunOptions::default()), &bytes);
    }

    fn names(run: &TemplateRun) -> Vec<&str>
    {
        return run.listed.iter().filter_map(|index| return run.rows.get(*index)).map(|row| return row.name.as_str()).collect();
    }

    #[test]
    fn a_part_of_the_tree_is_listed_once_it_is_unfolded()
    {
        let mut run = run("struct Pair { u8 one; u8 two; };\nPair first @ 0;\nPair second @ 2;", vec![1, 2, 3, 4]);
        assert_eq!(names(&run), ["first", "second"]);
        let second = run.listed.last().copied().expect("a row");
        run.fold_or_unfold(second);
        assert_eq!(names(&run), ["first", "second", "one", "two"]);
        assert!(run.is_unfolded(second));
        run.fold_or_unfold(second);
        assert_eq!(names(&run), ["first", "second"]);
    }

    #[test]
    fn a_file_that_is_one_structure_is_unfolded_from_the_start()
    {
        let run = run("struct Pair { u8 one; u8 two; };\nPair whole @ 0;", vec![1, 2]);
        assert_eq!(names(&run), ["whole", "one", "two"]);
        let places: Vec<_> = run.fields_in(&(1..2)).into_iter().map(|(place, _)| return place).collect();
        assert_eq!(places, [1..2], "only what lies there, and not the structure around it");
    }
}
