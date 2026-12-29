//! A script run over the open file. It works on a copy on a thread of its own, and what it makes of it
//! becomes one change of the document, which undo takes back.

use std::path::{Path, PathBuf};
use eframe::egui;
use crate::byte_templates::{MadeFile, Outcome, Question};
use crate::prelude::AppError;
use crate::workspace::byte_files::{keep_made_files, name_of_made, script_options};
use crate::workspace::file_templates::{KnownTemplate, find_script, known_scripts, read_script};
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// The name of the change in the document.
const LABEL: &str = "Script";

/// What a script left behind.
#[derive(Clone, Debug, Default)]
pub(crate) struct ScriptResult
{
    pub(crate) name: String,
    pub(crate) messages: Vec<String>,
    /// What it asked. The answers can be typed over, for another run.
    pub(crate) questions: Vec<Question>,
    pub(crate) made: Vec<MadeFile>,
    pub(crate) fault: Option<String>,
    pub(crate) has_changed: bool,
}

impl ScriptResult
{
    /// The files that it made, each with its size.
    pub(crate) fn made_names(&self) -> Vec<(String, usize)>
    {
        return self.made.iter().enumerate().map(|(index, made)| return (name_of_made(made, index), made.bytes.len())).collect();
    }
}

struct Running
{
    job: Job<Outcome>,
    /// How many changes the document had. The result is for that state and no other.
    changes: usize,
}

/// The scripts of the page.
#[derive(Default)]
pub(crate) struct ScriptsOfFile
{
    running: Option<Running>,
    /// Nothing until the side was opened.
    pub(crate) known: Option<Vec<KnownTemplate>>,
    /// The script that was run last.
    pub(crate) last: Option<PathBuf>,
    pub(crate) result: Option<ScriptResult>,
    /// Cursor and anchor when it was run, and those that it left. Unless somebody marks something else, another
    /// run is for what was marked before the first.
    ran_over: (u64, u64),
    left_at: (u64, u64),
    /// What it put on the clipboard, until it is there.
    pub(crate) to_clipboard: Option<Vec<u8>>,
}

impl ScriptsOfFile
{
    pub(crate) fn is_busy(&self) -> bool
    {
        return self.running.is_some();
    }
}

impl BytesPanelState
{
    fn count_of_changes(&self) -> usize
    {
        return self.open.as_ref().map_or(0, |open| return open.file.document.undo_labels().count());
    }

    /// Run the script that this names, a file or one that is known.
    pub(crate) fn run_script(&mut self, context: &egui::Context, script: &Path, answers: Vec<String>) -> Result<(), AppError>
    {
        // One byte is where the cursor is, and not something that was marked.
        let marked = if self.cursor == self.anchor { self.cursor..self.cursor } else { self.marked() };
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let path = find_script(&script.to_string_lossy())?;
        let source = content(open)?;
        let options = script_options(&path, open.file.path(), marked, answers);
        self.scripts.last = Some(path.clone());
        self.scripts.ran_over = (self.cursor, self.anchor);
        self.scripts.left_at = (self.cursor, self.anchor);
        self.scripts.result = None;
        // A script that uses the fields of a template needs one that ran, and that is the one the person ran last.
        let first = self.templates.last.clone().filter(|last| return last.extension().is_some_and(|ending| return ending.eq_ignore_ascii_case("bt")));
        let job = Job::begin(context, move |_| return Ok(read_script(&path, first.as_deref())?.run(&source, &options)));
        self.scripts.running = Some(Running { job, changes: self.count_of_changes() });
        return Ok(());
    }

    /// Run the last script again with the answers that were typed, over the file as it was before it.
    pub(crate) fn run_script_again(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let (Some(last), Some(result)) = (self.scripts.last.clone(), self.scripts.result.clone()) else
        {
            return Ok(());
        };
        let now = (self.cursor, self.anchor);
        let marked = if now == self.scripts.left_at { self.scripts.ran_over } else { now };
        let was_last = self.open.as_ref().is_some_and(|open| return open.file.document.undo_labels().next() == Some(LABEL));
        if result.has_changed && was_last
        {
            self.undo();
        }
        (self.cursor, self.anchor) = marked;
        let answers = result.questions.into_iter().map(|question| return question.answer).collect();
        return self.run_script(context, &last, answers);
    }

    /// Take in what the script made of the file.
    pub(crate) fn follow_script(&mut self) -> Result<(), AppError>
    {
        if self.scripts.known.is_none()
        {
            self.scripts.known = Some(known_scripts());
        }
        let Some((done, changes)) = self.scripts.running.as_ref().and_then(|running| return Some((running.job.take()?, running.changes))) else
        {
            return Ok(());
        };
        self.scripts.running = None;
        let outcome = done?;
        if changes != self.count_of_changes()
        {
            return Err(AppError::Usage("the file was changed while the script ran over it, so nothing was taken over; run it again".to_string()));
        }
        let name = self.scripts.last.as_ref().and_then(|path| return path.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        // A script that stopped half way has only done half of what it is for.
        let written = outcome.written.filter(|_| return outcome.fault.is_none());
        self.scripts.result = Some(ScriptResult {
            name,
            messages: outcome.messages.iter().map(|message| return message.text.clone()).collect(),
            questions: outcome.questions,
            made: outcome.made,
            fault: outcome.fault.as_ref().map(ToString::to_string),
            has_changed: false,
        });
        self.scripts.to_clipboard = outcome.clipboard;
        if let (Some(written), Some(open)) = (written, &mut self.open)
        {
            open.file.document.replace_content(LABEL, &written).map_err(AppError::Usage)?;
            let first = open.file.document.changed_stretches().first().copied();
            let has_changed = self.count_of_changes() > changes;
            if let Some(result) = &mut self.scripts.result
            {
                result.has_changed = has_changed;
            }
            if let Some(first) = first.filter(|_| return has_changed)
            {
                self.go_to(first.at, first.length);
                self.scripts.left_at = (self.cursor, self.anchor);
            }
        }
        return Ok(());
    }

    /// Write the files that the script made into a folder.
    pub(crate) fn keep_made(&self, folder: &Path) -> Result<usize, AppError>
    {
        let made = self.scripts.result.as_ref().map_or(&[][..], |result| return result.made.as_slice());
        return keep_made_files(folder, made).map(|paths| return paths.len());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use std::time::{Duration, Instant};

    fn finished(panel: &mut BytesPanelState) -> Result<(), AppError>
    {
        let begun = Instant::now();
        while panel.scripts.is_busy()
        {
            assert!(begun.elapsed() < Duration::from_secs(20), "the script does not end");
            std::thread::sleep(Duration::from_millis(5));
            panel.follow_script()?;
        }
        return Ok(());
    }

    fn bytes(panel: &BytesPanelState) -> Vec<u8>
    {
        use crate::byte_editing::source::ByteSource;
        return panel.open.as_ref().expect("a file").file.document.bytes_up_to(0, 100);
    }

    #[test]
    fn a_script_changes_what_is_marked_and_again_with_another_answer()
    {
        let root = test_fixture_root("bytes-script");
        let (file, script) = (root.join("some.bin"), root.join("fill.1sc"));
        std::fs::write(&file, [1, 9, 3, 4]).expect("the file");
        std::fs::write(&script, "int by = InputNumber(\"Fill\", \"With what?\", \"9\"); OverwriteBytes(GetSelStart(), GetSelSize(), by); FileSaveRange(\"part.bin\", 0, 1);").expect("the script");
        let context = egui::Context::default();
        let mut panel = BytesPanelState::default();
        panel.open(&file).expect("opened");
        // Something was changed by hand before, which stays.
        panel.go_to(3, 1);
        panel.type_byte(5).expect("typed");
        panel.go_to(1, 2);
        panel.run_script(&context, &script, Vec::new()).expect("it begins");
        finished(&mut panel).expect("it ends");
        assert_eq!((bytes(&panel), panel.marked()), (vec![1, 9, 9, 5], 2..4), "it shows what is different now");
        panel.scripts.result.as_mut().expect("a result").questions.first_mut().expect("a question").answer = "7".to_string();
        panel.run_script_again(&context).expect("it begins");
        finished(&mut panel).expect("it ends");
        assert_eq!(bytes(&panel), [1, 7, 7, 5]);
        let result = panel.scripts.result.clone().expect("a result");
        assert_eq!((result.has_changed, result.made_names()), (true, vec![("part.bin".to_string(), 1)]));
        assert_eq!(panel.keep_made(&root.join("made")).expect("written"), 1);
        // The first run was taken back before the second, so one step leads to the file as it was.
        panel.undo();
        assert_eq!(bytes(&panel), [1, 9, 3, 5]);
        panel.undo();
        assert!(!panel.has_unwritten());
        assert_eq!(std::fs::read(&file).expect("the file"), [1, 9, 3, 4], "nothing is written before somebody says so");
    }

    #[test]
    fn a_script_that_stops_or_comes_too_late_changes_nothing()
    {
        let root = test_fixture_root("bytes-script-stops");
        let (file, script) = (root.join("some.bin"), root.join("half.1sc"));
        std::fs::write(&file, [1, 2]).expect("the file");
        std::fs::write(&script, "WriteByte(0, 9); ReadByte(100);").expect("the script");
        let context = egui::Context::default();
        let mut panel = BytesPanelState::default();
        panel.open(&file).expect("opened");
        panel.run_script(&context, &script, Vec::new()).expect("it begins");
        finished(&mut panel).expect("it ends");
        assert_eq!(bytes(&panel), [1, 2]);
        assert!(panel.scripts.result.as_ref().is_some_and(|result| return result.fault.is_some()));

        std::fs::write(&script, "WriteByte(0, 9);").expect("the script");
        panel.run_script(&context, &script, Vec::new()).expect("it begins");
        panel.type_byte(5).expect("typed meanwhile");
        let why = finished(&mut panel).expect_err("it is too late").to_string();
        assert!(why.contains("while the script ran"), "{why}");
        assert_eq!(bytes(&panel), [5, 2]);
    }
}
