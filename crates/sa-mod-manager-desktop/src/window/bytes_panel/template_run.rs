//! A template run over the open file: the tree of fields it found, and which part of it is unfolded.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use eframe::egui;
use crate::byte_editing::source::{ByteSource, FileBytes};
use crate::byte_templates::{Field, Outcome, RunOptions};
use crate::prelude::AppError;
use crate::workspace::byte_files::HeldBytes;
use crate::workspace::file_templates::{KnownTemplate, find_template, fitting_templates, read_template};
use super::{BytesPanelState, OpenBytes};
use super::super::own_thread::Job;

/// The texts of a large game have a quarter of a million fields. More than this take the room of a large file.
pub(super) const MOST_FIELDS: usize = 300_000;
pub(super) const MOST_STEPS: u64 = 40_000_000;
/// The content is copied for the thread up to this size. Of a larger file it reads what is on the disk.
const MOST_COPIED: u64 = 128 * 1024 * 1024;

/// One field in the list.
#[derive(Clone, Debug)]
pub(crate) struct TemplateRow
{
    pub(crate) depth: usize,
    /// Without those in it, which have rows of their own.
    pub(crate) field: Field,
    /// The value as one line.
    pub(crate) value: String,
    pub(crate) has_children: bool,
}

/// What a template found.
#[derive(Clone, Debug, Default)]
pub(crate) struct TemplateRun
{
    pub(crate) name: String,
    pub(crate) rows: Vec<TemplateRow>,
    /// The rows that are listed: those whose parents are all unfolded, or those that a search finds with what they are in.
    pub(crate) listed: Vec<usize>,
    unfolded: BTreeSet<usize>,
    /// Letters of the name or the value of a field.
    pub(crate) sought: String,
    /// How many fields the search finds.
    pub(crate) found: usize,
    /// What the template said, and why it stopped, when it did.
    pub(crate) messages: Vec<String>,
    pub(crate) fault: Option<String>,
    /// The row that was clicked last.
    pub(crate) chosen: Option<usize>,
    /// How many bytes the file had. When it has another number, the places are not known any more.
    end: u64,
}

impl TemplateRun
{
    fn of(name: String, outcome: &Outcome, source: &dyn ByteSource) -> Self
    {
        let rows = outcome.walk().filter(|walked| return !walked.field.is_hidden).map(|walked| {
            let field = walked.field;
            return TemplateRow {
                depth: walked.depth,
                field: without_children(field),
                value: field.shown_value(source),
                has_children: field.children.iter().any(|child| return !child.is_hidden),
            };
        });
        let outputs = outcome.outputs.iter().map(|(name, value)| return format!("{name} = {value}"));
        let mut run = Self {
            name,
            rows: rows.collect(),
            messages: outcome.messages.iter().map(|message| return message.text.clone()).chain(outputs).collect(),
            fault: outcome.fault.as_ref().map(ToString::to_string),
            end: source.end(),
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

    pub(crate) fn list(&mut self)
    {
        self.listed.clear();
        let sought = self.sought.trim().to_lowercase();
        if !sought.is_empty()
        {
            self.list_found(&sought);
            return;
        }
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

    /// List what has these letters, each with the fields that it is in, so that one sees where it belongs.
    fn list_found(&mut self, sought: &str)
    {
        self.found = 0;
        let mut depth = 0;
        for (index, row) in self.rows.iter().enumerate().rev()
        {
            let is_found = row.field.name.to_lowercase().contains(sought) || row.value.to_lowercase().contains(sought);
            self.found = self.found.saturating_add(usize::from(is_found));
            // From the end on, the next one that is less deep is what the last one is in.
            if is_found || row.depth < depth
            {
                self.listed.push(index);
                depth = row.depth;
            }
        }
        self.listed.reverse();
    }

    pub(crate) fn is_unfolded(&self, index: usize) -> bool
    {
        return !self.sought.trim().is_empty() || self.unfolded.contains(&index);
    }

    pub(crate) fn fold_or_unfold(&mut self, index: usize)
    {
        if !self.unfolded.remove(&index)
        {
            self.unfolded.insert(index);
        }
        self.list();
    }

    /// Stay as it was with what an earlier run over the same file showed: what is unfolded, and the row that is chosen.
    fn stay_like(&mut self, earlier: Self)
    {
        let is_same = self.name == earlier.name && self.rows.len() == earlier.rows.len();
        self.sought = earlier.sought;
        if is_same
        {
            (self.unfolded, self.chosen) = (earlier.unfolded, earlier.chosen);
        }
        self.list();
    }

    /// The fields without others in them that are in this stretch, with the colour the template gives them.
    pub(crate) fn fields_in(&self, stretch: &std::ops::Range<u64>) -> Vec<(std::ops::Range<u64>, Option<[u8; 3]>)>
    {
        let fields = self.rows.iter().filter(|row| return !row.has_children && row.field.at < stretch.end);
        let places = fields.map(|row| return (row.place(), row.field.color));
        return places.filter(|(place, _)| return place.end > stretch.start).collect();
    }
}

impl TemplateRow
{
    pub(crate) fn place(&self) -> std::ops::Range<u64>
    {
        return self.field.at..self.field.at.saturating_add(self.field.length);
    }
}

fn without_children(field: &Field) -> Field
{
    return Field {
        name: field.name.clone(),
        type_name: field.type_name.clone(),
        at: field.at,
        length: field.length,
        value: field.value.clone(),
        shown: field.shown.clone(),
        color: field.color,
        comment: field.comment.clone(),
        is_hidden: field.is_hidden,
        children: Vec::new(),
    };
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
            let mut run = done?;
            if let Some(earlier) = templates.run.take()
            {
                run.stay_like(earlier);
            }
            templates.run = Some(run);
        }
        return Ok(());
    }

    /// Run the template that this names, a file or one that is known.
    pub(crate) fn run_template(&mut self, context: &egui::Context, template: &Path) -> Result<(), AppError>
    {
        self.templates.run = None;
        return self.begin_template(context, template);
    }

    /// Run a template to its end, and choose the first field of that name. For a picture, which cannot click.
    pub(super) fn show_template_with(&mut self, template: &Path, field: &str) -> Result<(), AppError>
    {
        let context = egui::Context::default();
        self.run_template(&context, template)?;
        while self.templates.running.is_some()
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.follow_templates(&context)?;
        }
        if let Some(run) = &mut self.templates.run
        {
            run.chosen = run.rows.iter().position(|row| return row.field.name == field);
        }
        return Ok(());
    }

    /// Run the last template once more. What it found before is shown until it is done.
    pub(crate) fn run_template_again(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        return self.templates.last.clone().map_or(Ok(()), |last| return self.begin_template(context, &last));
    }

    /// Let the chosen field say `text`. The template is run again, as others can depend on it.
    pub(crate) fn write_field(&mut self, context: &egui::Context, text: &str) -> Result<(), AppError>
    {
        let row = self.templates.run.as_ref().and_then(|run| return Some((run.end, run.rows.get(run.chosen?)?.field.clone())));
        let Some(((end, field), open)) = row.zip(self.open.as_mut()) else
        {
            return Ok(());
        };
        let document = &mut open.file.document;
        if document.end() != end
        {
            return Err(AppError::Usage("bytes were put in or taken out since the template was run; run it again first".to_string()));
        }
        let bytes = field.changed(text, document).map_err(AppError::Usage)?;
        document.replace_all(&field.name, &[(field.at..field.at.saturating_add(field.length), bytes)]).map_err(AppError::Usage)?;
        self.go_to(field.at, field.length.max(1));
        return self.run_template_again(context);
    }

    fn begin_template(&mut self, context: &egui::Context, template: &Path) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let path = find_template(&template.to_string_lossy())?;
        let source = content(open)?;
        self.templates.last = Some(path.clone());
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
        return run.listed.iter().filter_map(|index| return run.rows.get(*index)).map(|row| return row.field.name.as_str()).collect();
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
    fn a_search_finds_names_and_values_and_shows_what_they_are_in()
    {
        let mut run = run("struct Man { char name[4]; u8 age; };\nstruct Men { Man men[2]; };\nMen first @ 0;\nMen second @ 10;", b"carl\x14john\x1Eryder\x28ryu\0\x32".to_vec());
        run.sought = "JOHN".to_string();
        run.list();
        assert_eq!((names(&run), run.found), (vec!["first", "men", "[1]", "name"], 1));
        assert!(run.is_unfolded(0));
        run.sought = "age".to_string();
        run.list();
        assert_eq!(run.found, 4);
        assert_eq!(names(&run), ["first", "men", "[0]", "age", "[1]", "age", "second", "men", "[0]", "age", "[1]", "age"]);
        let mut later = TemplateRun { sought: String::new(), ..run.clone() };
        later.stay_like(run.clone());
        assert_eq!(later.listed, run.listed, "a second run is searched as the first one was");
        run.sought.clear();
        run.list();
        assert_eq!(names(&run), ["first", "second"], "nothing was unfolded by the search");
    }

    #[test]
    fn a_file_that_is_one_structure_is_unfolded_from_the_start()
    {
        let run = run("struct Pair { u8 one; u8 two; };\nPair whole @ 0;", vec![1, 2]);
        assert_eq!(names(&run), ["whole", "one", "two"]);
        let places: Vec<_> = run.fields_in(&(1..2)).into_iter().map(|(place, _)| return place).collect();
        assert_eq!(places, [1..2], "only what lies there, and not the structure around it");
    }

    #[test]
    fn a_second_run_looks_like_the_one_before_unless_it_found_other_fields()
    {
        let text = "struct Pair { u8 one; u8 two; };\nPair first @ 0;\nPair second @ 2;";
        let mut earlier = run(text, vec![1, 2, 3, 4]);
        earlier.fold_or_unfold(3);
        earlier.chosen = Some(4);
        let mut later = run(text, vec![1, 2, 9, 4]);
        later.stay_like(earlier.clone());
        assert_eq!((names(&later), later.chosen), (vec!["first", "second", "one", "two"], Some(4)));
        let mut other = run("u8 one @ 0;", vec![1, 2, 3, 4]);
        other.stay_like(earlier);
        assert_eq!((names(&other), other.chosen), (vec!["one"], None));
    }
}
