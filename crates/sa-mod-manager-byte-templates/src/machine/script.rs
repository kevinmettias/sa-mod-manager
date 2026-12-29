//! What a script does beyond looking: it changes the file, makes new ones and asks questions. Nothing of
//! it leaves the run. Whoever runs the script gets the bytes, and decides what becomes of them.

use super::{Machine, Stop};
use crate::outcome::{Level, MadeFile, Outcome, Question, RunOptions};
use crate::syntax::Scalar;
use std::ops::Range;

/// As large as a file may be that a script changes, and as all that it makes may be together.
const MOST_BYTES: usize = 128 << 20;
const MOST_FILES: usize = 256;
const MOST_QUESTIONS: usize = 1000;

/// A file that a script works on.
#[derive(Default)]
struct OpenFile
{
    name: String,
    /// Its bytes while another file is worked on. Nothing for the file as it came.
    own: Option<Vec<u8>>,
    position: u64,
    selection: Range<u64>,
    is_closed: bool,
    /// The person let the script open it. It is not new, and what is changed in it is only kept when it is saved.
    is_from_outside: bool,
    /// The script has put it somewhere under a name of its own.
    is_saved: bool,
}

/// What a run keeps for a script.
pub(crate) struct Script
{
    /// The first is the file that the script runs over.
    files: Vec<OpenFile>,
    /// Which one is worked on. Its bytes are with the reader.
    current: usize,
    is_changed: bool,
    answers: std::vec::IntoIter<String>,
    questions: Vec<Question>,
    pub clipboard: Option<Vec<u8>>,
    made: Vec<MadeFile>,
    /// What the values are that a function is given, where the script says so with `(ushort)5`.
    pub kinds: Vec<Option<Scalar>>,
    /// Where the row of random numbers is.
    pub random: Option<u64>,
}

impl Script
{
    pub(super) fn new(options: &RunOptions) -> Self
    {
        let file = OpenFile { name: options.file_name.clone(), selection: options.selection.clone(), ..OpenFile::default() };
        return Self {
            files: vec![file],
            current: 0,
            is_changed: false,
            answers: options.answers.clone().into_iter(),
            questions: Vec::new(),
            clipboard: None,
            made: Vec::new(),
            kinds: Vec::new(),
            random: None,
        };
    }

    /// The file that is worked on now, as its number and its name.
    pub fn current(&self) -> (usize, &str)
    {
        return (self.current, self.files.get(self.current).map_or("", |file| return file.name.as_str()));
    }

    pub fn file_count(&self) -> usize
    {
        return self.files.iter().filter(|file| return !file.is_closed).count();
    }

    /// The number of the file that has this name.
    pub fn number_of(&self, name: &str) -> Option<usize>
    {
        return self.files.iter().position(|file| return !file.is_closed && file.name.eq_ignore_ascii_case(name));
    }

    /// What is marked in the file that is worked on. It begins where the cursor is.
    pub fn selection(&self) -> Range<u64>
    {
        return self.files.get(self.current).map(|file| return file.selection.clone()).unwrap_or_default();
    }

    pub fn select(&mut self, selection: Range<u64>)
    {
        if let Some(file) = self.files.get_mut(self.current)
        {
            file.selection = selection;
        }
    }
}

fn wide(length: usize) -> u64
{
    return u64::try_from(length).unwrap_or(u64::MAX);
}

impl Machine<'_>
{
    /// Whether it may change the file. A template that would, and may not, is told on once.
    pub(crate) fn may_change(&mut self) -> bool
    {
        if !self.options.may_change
        {
            self.warn_once("the template writes into the file, which is left out");
        }
        return self.options.may_change;
    }

    /// The bytes of the file, to be changed. It will be `length` long afterwards.
    fn changeable(&mut self, length: u64) -> Result<&mut Vec<u8>, Stop>
    {
        let before = self.reader.end();
        if before.max(length) > wide(MOST_BYTES)
        {
            return Err(self.limit(format!("a script can only change files of up to {MOST_BYTES} bytes")));
        }
        if !self.reader.is_own()
        {
            self.pay_for_reading(before)?;
        }
        // Where the lines begin may be somewhere else afterwards.
        self.line_begins = None;
        if self.script.current == 0
        {
            self.script.is_changed = true;
        }
        let refused = self.fault("the file cannot be read as a whole");
        return self.reader.own().ok_or(refused);
    }

    /// Puts `bytes` over what stands at `at`. Behind its end the file grows, with zeros in a gap.
    pub(crate) fn put(&mut self, at: u64, bytes: &[u8]) -> Result<(), Stop>
    {
        if !self.may_change()
        {
            return Ok(());
        }
        self.pay_for(bytes.len())?;
        let end = at.saturating_add(wide(bytes.len()));
        let own = self.changeable(end)?;
        if let (Ok(from), Ok(to)) = (usize::try_from(at), usize::try_from(end))
        {
            if own.len() < to
            {
                own.resize(to, 0);
            }
            if let Some(place) = own.get_mut(from..to)
            {
                place.copy_from_slice(bytes);
            }
        }
        return Ok(());
    }

    /// Puts `bytes` in place of every one of `places`, which stand in ascending order. What is behind them moves.
    pub(crate) fn replace_places(&mut self, places: &[Range<u64>], bytes: &[u8]) -> Result<(), Stop>
    {
        if places.is_empty() || !self.may_change()
        {
            return Ok(());
        }
        let before = self.reader.end();
        self.pay_for_reading(before)?;
        let added = wide(bytes.len()).saturating_mul(wide(places.len()));
        self.pay_for_reading(added)?;
        let own = self.changeable(before.saturating_add(added))?;
        let old = std::mem::take(own);
        let mut from = 0;
        for place in places
        {
            let (start, end) = (usize::try_from(place.start).unwrap_or(usize::MAX), usize::try_from(place.end).unwrap_or(usize::MAX));
            own.extend_from_slice(old.get(from..start.min(old.len())).unwrap_or_default());
            own.extend_from_slice(bytes);
            from = end.min(old.len());
        }
        own.extend_from_slice(old.get(from..).unwrap_or_default());
        return Ok(());
    }

    /// Makes an empty file and says its number.
    pub(crate) fn new_file(&mut self, is_active: bool) -> Result<usize, Stop>
    {
        if self.script.files.len() >= MOST_FILES
        {
            return Err(self.limit(format!("the script makes more than {MOST_FILES} files")));
        }
        let index = self.script.files.len();
        self.script.files.push(OpenFile { own: Some(Vec::new()), ..OpenFile::default() });
        if is_active
        {
            self.select_file(index);
        }
        return Ok(index);
    }

    /// Opens one of the files that the script may open, and goes on in it. Nothing when it is none of them.
    pub(crate) fn open_file(&mut self, name: &str) -> Result<Option<usize>, Stop>
    {
        if let Some(open) = self.script.number_of(name)
        {
            self.select_file(open);
            return Ok(Some(open));
        }
        let Some(other) = self.options.other_files.iter().find(|other| return other.name.eq_ignore_ascii_case(name)) else
        {
            return Ok(None);
        };
        self.pay_for_reading(wide(other.bytes.len()))?;
        let index = self.new_file(false)?;
        if let Some(file) = self.script.files.get_mut(index)
        {
            file.name.clone_from(&other.name);
            file.own = Some(other.bytes.clone());
            file.is_from_outside = true;
        }
        self.select_file(index);
        return Ok(Some(index));
    }

    /// How a script is called that is running.
    pub(crate) fn script_name(&self) -> &str
    {
        return &self.options.script_name;
    }

    /// Goes on in another file. `false` when there is none of this number.
    pub(crate) fn select_file(&mut self, index: usize) -> bool
    {
        let current = self.script.current;
        if index == current
        {
            return true;
        }
        let Some(coming) = self.script.files.get_mut(index).filter(|file| return !file.is_closed) else
        {
            return false;
        };
        let (own, position) = (coming.own.take(), coming.position);
        let own = self.reader.swap(own);
        let position = std::mem::replace(&mut self.position, position);
        if let Some(leaving) = self.script.files.get_mut(current)
        {
            leaving.position = position;
            leaving.own = if leaving.is_closed { None } else { own };
        }
        self.script.current = index;
        self.line_begins = None;
        self.bits = None;
        return true;
    }

    /// Lets go of a file that the script made. The one it runs over stays, and is worked on again.
    pub(crate) fn close_file(&mut self)
    {
        let current = self.script.current;
        if let Some(file) = self.script.files.get_mut(current).filter(|_| return current != 0)
        {
            file.is_closed = true;
            self.select_file(0);
        }
    }

    /// Keeps the file as it is now under a name. The one the script runs over is not changed then.
    pub(crate) fn save_file(&mut self, name: &str) -> Result<(), Stop>
    {
        self.make_file(name, 0..self.reader.end())?;
        let current = self.script.current;
        if let Some(file) = self.script.files.get_mut(current)
        {
            file.name = name.to_string();
            file.is_saved = true;
        }
        return Ok(());
    }

    /// Keeps a stretch of the file under a name.
    pub(crate) fn make_file(&mut self, name: &str, range: Range<u64>) -> Result<(), Stop>
    {
        let length = range.end.min(self.reader.end()).saturating_sub(range.start);
        self.pay_for_reading(length)?;
        self.script.made.retain(|made| return !made.name.eq_ignore_ascii_case(name));
        let others: usize = self.script.made.iter().map(|made| return made.bytes.len()).sum();
        let length = usize::try_from(length).ok().filter(|length| return others.saturating_add(*length) <= MOST_BYTES && self.script.made.len() < MOST_FILES);
        let length = length.ok_or_else(|| return self.limit(format!("the script makes more than {MOST_FILES} files or {MOST_BYTES} bytes")))?;
        let bytes = self.reader.bytes(range.start, length).ok_or_else(|| return self.fault("this part of the file cannot be read"))?;
        self.script.made.push(MadeFile { name: name.to_string(), bytes });
        return Ok(());
    }

    /// Whether questions are answered by somebody, or told to them.
    pub(crate) fn is_asking(&self) -> bool
    {
        return self.options.may_change || !self.options.answers.is_empty();
    }

    /// The next answer that was given beforehand, or what is suggested.
    pub(crate) fn ask(&mut self, text: String, suggested: String) -> Result<String, Stop>
    {
        if self.script.questions.len() >= MOST_QUESTIONS
        {
            return Err(self.limit(format!("the script asks more than {MOST_QUESTIONS} questions")));
        }
        let given = self.script.answers.next();
        let is_given = given.is_some();
        let answer = given.unwrap_or(suggested);
        if !self.is_asking()
        {
            self.say(Level::Warning, format!("the template asks `{text}`, and `{answer}` is taken for the answer"));
        }
        self.script.questions.push(Question { text, answer: answer.clone(), is_given });
        return Ok(answer);
    }

    pub(crate) fn has_templates(&self) -> bool
    {
        return !self.program.templates.is_empty();
    }

    /// The number of a template that the script can run.
    pub(crate) fn template_named(&self, name: &str) -> Option<usize>
    {
        return self.program.templates.iter().position(|known| return known.name.eq_ignore_ascii_case(crate::parsing::last_part(name)));
    }

    /// Runs a template from the beginning of the file, as if it stood in no function. The fields it finds are there
    /// for the script from then on.
    pub(crate) fn run_template(&mut self, index: usize) -> Result<(), Stop>
    {
        let Some(template) = self.program.templates.get(index) else
        {
            return Ok(());
        };
        let inner = self.frames.split_off(self.frames.len().min(1));
        let around = (self.position, self.endian, self.bits.take());
        (self.position, self.endian) = (0, self.view.endian);
        let done = self.run_all(&template.body).map(drop);
        (self.position, self.endian, self.bits) = around;
        self.frames.extend(inner);
        return done;
    }

    /// Goes back to the file that the script runs over, which its fields are in.
    pub(super) fn end_script(&mut self)
    {
        self.select_file(0);
    }

    /// Hands out what the script made of the file, and what else it made.
    pub(super) fn hand_out(&mut self, outcome: &mut Outcome)
    {
        let own = self.reader.swap(None);
        let mut files = std::mem::take(&mut self.script.files).into_iter();
        if let Some(first) = files.next()
        {
            // What was saved under another name is a new file, and the old one stays.
            outcome.written = own.filter(|_| return self.script.is_changed && !first.is_saved);
            outcome.selection = first.selection;
        }
        outcome.made = std::mem::take(&mut self.script.made);
        for file in files.filter(|file| return !file.is_closed && !file.is_saved && !file.is_from_outside)
        {
            let bytes = file.own.unwrap_or_default();
            if !bytes.is_empty()
            {
                outcome.made.push(MadeFile { name: file.name, bytes });
            }
        }
        outcome.questions = std::mem::take(&mut self.script.questions);
        outcome.clipboard = self.script.clipboard.take();
    }
}
