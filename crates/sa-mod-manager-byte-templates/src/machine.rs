//! Runs a template over some bytes and keeps what it finds.

mod arrays;
mod assignments;
mod attributes;
mod bits;
mod calls;
mod declarations;
mod enumerations;
mod expressions;
mod frames;
mod harvest;
mod long_arrays;
mod members;
mod nodes;
mod operators;
mod past_end;
mod placing;
mod reading;
mod script;
mod sections;
mod statements;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
mod types;
mod values;
mod view;

pub(crate) use self::attributes::color_of_number;
pub(crate) use self::nodes::{Label, NodeId, Shape};
pub(crate) use self::operators::{Texts, same_text};
pub(crate) use self::reading::{decode, encode, turned};
pub(crate) use self::types::{Argument, Arguments, Kind};
pub(crate) use self::values::Value;

use self::bits::BitCursor;
use self::enumerations::EnumTable;
use self::frames::{Frame, FrameKind};
use self::nodes::Nodes;
use self::reading::Reader;
use self::script::Script;
use self::view::View;
use crate::fault::{Place, Refusal, Stack};
use crate::names::Name;
use crate::outcome::{Level, Message, Outcome, RunOptions};
use crate::syntax::{Attribute, Program};
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::Endian;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The longest text and the longest list that a template may make for itself.
pub(crate) const MOST_LENGTH: usize = 1 << 20;
const MOST_MESSAGES: usize = 5_000;
/// As deep as a template may ask to go. What is found is as deep, and everybody who takes it
/// apart needs some of the stack for each level.
const MOST_DEPTH: usize = 512;
/// As many fields as a template may ask for.
const MOST_FIELDS: usize = 1_000_000;
/// Making this many bytes counts as one step.
const BYTES_IN_A_STEP: u64 = 4;

/// Why a run does not go on.
#[derive(Debug)]
pub(crate) enum Stop
{
    /// The template is wrong, or the file is not what it takes it for.
    Fault(Box<Refusal>),
    /// It wants more than it may have, which no `try` helps against.
    Limit(Box<Refusal>),
    /// It has said that it is done.
    Done,
}

/// What comes after a statement.
#[derive(Debug)]
pub(crate) enum Flow
{
    Next,
    Break,
    Continue,
    Return(Value),
}

/// How bits after a colon share a number, in the templates of the 010 Editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BitOrder
{
    /// Whether the first ones are the lowest. `None`: as the order of bytes says.
    pub is_right_to_left: Option<bool>,
    /// Whether bits that do not fit into the rest of a number begin another.
    pub is_padded: bool,
}

pub(crate) struct Machine<'t>
{
    pub program: &'t Program,
    pub reader: Reader<'t>,
    options: &'t RunOptions,
    pub nodes: Nodes<'t>,
    most_fields: usize,
    frames: Vec<Frame<'t>>,
    /// Where the next thing is placed, as the source counts.
    pub position: u64,
    pub view: View,
    /// The order of the bytes of what is read now, which a structure can have for itself.
    pub endian: Endian,
    bits: Option<BitCursor>,
    pub bit_order: BitOrder,
    /// The colour that a template has chosen for what comes next.
    pub color: Option<[u8; 3]>,
    /// The index of each array that is being placed, the innermost last.
    pub indices: Vec<u64>,
    steps_left: u64,
    depth: usize,
    most_depth: usize,
    stack: Stack,
    /// Where in the template it is.
    pub place: Place,
    /// Whether what is placed is only in the template, and reads nothing.
    is_detached: bool,
    /// Set while attributes are worked out.
    is_dressing: bool,
    /// What a template shows of its fields once it has read them all.
    later: Vec<(NodeId, &'t Attribute)>,
    /// Fields whose text is being made.
    showing: Vec<NodeId>,
    /// What the next field goes into, when it is not the structure that is being read.
    next_parent: Option<NodeId>,
    enumerations: HashMap<u32, Rc<EnumTable>>,
    /// Those that are being worked out, each with the frame that has the entries so far.
    open_enumerations: Vec<(u32, usize)>,
    /// Sizes of types that were worked out.
    sizes: HashMap<u32, u64>,
    constants: HashMap<Name, Value>,
    messages: Vec<Message>,
    /// The last message is still being written.
    is_message_open: bool,
    /// Said once and not again.
    warned: HashSet<&'static str>,
    /// How many fields were placed behind the end of the file.
    lost: u32,
    /// Where the lines of the file begin, once somebody has asked.
    pub line_begins: Option<Rc<Vec<u64>>>,
    /// The bytes that the template made for itself.
    sections: Vec<Vec<u8>>,
    /// Which of them is read now; 0 is the file.
    section: usize,
    pub script: Script,
}

impl<'t> Machine<'t>
{
    pub fn new(program: &'t Program, source: &'t dyn ByteSource, options: &'t RunOptions, stack_bytes: usize) -> Self
    {
        let base = if options.base == 0 { program.pragmas.base.unwrap_or_default() } else { options.base };
        let endian = program.pragmas.endian.unwrap_or_default();
        let most_fields = options.most_fields.max(program.pragmas.fields.unwrap_or_default().min(MOST_FIELDS));
        let mut machine = Self {
            program,
            reader: Reader::new(source),
            options,
            nodes: Nodes::new(most_fields),
            most_fields,
            frames: Vec::new(),
            position: options.start,
            view: View { start: 0, base, endian },
            endian,
            bits: None,
            bit_order: BitOrder { is_right_to_left: None, is_padded: true },
            color: None,
            indices: Vec::new(),
            steps_left: options.most_steps,
            depth: 0,
            most_depth: options.most_depth.max(program.pragmas.depth.unwrap_or_default()).min(MOST_DEPTH),
            stack: Stack::new(stack_bytes),
            place: Place::default(),
            is_detached: false,
            is_dressing: false,
            later: Vec::new(),
            showing: Vec::new(),
            next_parent: None,
            enumerations: HashMap::new(),
            open_enumerations: Vec::new(),
            sizes: HashMap::new(),
            constants: crate::natives::constants(program),
            messages: Vec::new(),
            is_message_open: false,
            warned: HashSet::new(),
            lost: 0,
            line_begins: None,
            sections: Vec::new(),
            section: 0,
            script: Script::new(options),
        };
        let mut top = Frame::new(FrameKind::Group, Nodes::ROOT);
        top.is_file = true;
        machine.frames.push(top);
        return machine;
    }

    /// Runs everything, and says whether a larger stack would have helped. What was found
    /// before a fault is kept.
    pub fn run(mut self) -> (Outcome, bool)
    {
        let program = self.program;
        let begun = if program.begins_with_template { self.run_template(0) } else { Ok(()) };
        let mut stopped = begun.and_then(|()| return self.run_all(&program.body).map(drop));
        if let (Ok(()), Some(main)) = (&stopped, program.main)
        {
            stopped = self.call_function(main, Vec::new()).map(drop);
        }
        self.end_script();
        if let Err(Stop::Limit(_)) = self.dress_later()
        {
            self.say(Level::Warning, "showing all the fields the way the template says takes too long, so some are shown plainly");
        }
        let fault = match stopped
        {
            Ok(()) | Err(Stop::Done) => None,
            Err(Stop::Fault(refusal) | Stop::Limit(refusal)) => Some(refusal.into_fault(&program.files)),
        };
        let outputs = self.outputs();
        let fields = self.harvest();
        let mut outcome = Outcome::new(fields, std::mem::take(&mut self.messages), outputs, fault);
        self.hand_out(&mut outcome);
        return (outcome, self.stack.is_used_up);
    }

    pub fn is_template(&self) -> bool
    {
        return self.program.dialect.is_of_editor();
    }

    /// A fault where the template is now.
    pub fn fault(&self, message: impl Into<String>) -> Stop
    {
        return Stop::Fault(Box::new(Refusal::new(self.place, message)));
    }

    pub fn limit(&self, message: impl Into<String>) -> Stop
    {
        return Stop::Limit(Box::new(Refusal::new(self.place, message)));
    }

    /// Counts one step, so that nothing goes on without an end.
    fn step(&mut self, place: Place) -> Result<(), Stop>
    {
        self.place = place;
        return self.take_steps(1);
    }

    pub fn take_steps(&mut self, count: u64) -> Result<(), Stop>
    {
        let Some(left) = self.steps_left.checked_sub(count) else
        {
            self.steps_left = 0;
            return Err(self.limit(format!("the template takes more than {} steps, so it may never end", self.options.most_steps)));
        };
        self.steps_left = left;
        return Ok(());
    }

    /// Counts the work and the room that `bytes` take.
    pub fn pay_for(&mut self, bytes: usize) -> Result<(), Stop>
    {
        if bytes > MOST_LENGTH.saturating_mul(size_of::<Value>())
        {
            return Err(self.limit(format!("a text or list in the template is longer than {MOST_LENGTH}")));
        }
        return self.take_steps(u64::try_from(bytes).unwrap_or(u64::MAX) / BYTES_IN_A_STEP);
    }

    /// Counts looking through `bytes` of the file, which is much faster.
    pub fn pay_for_reading(&mut self, bytes: u64) -> Result<(), Stop>
    {
        return self.take_steps(bytes / 64);
    }

    /// Goes one deeper, into a structure or a function.
    pub fn enter(&mut self) -> Result<(), Stop>
    {
        if self.depth >= self.most_depth || !self.stack.has_room()
        {
            return Err(self.limit(format!("structures or functions are nested more than {} deep", self.depth)));
        }
        self.depth = self.depth.saturating_add(1);
        return Ok(());
    }

    pub fn leave(&mut self)
    {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Goes on somewhere else, where no number with bits left in it is.
    pub fn move_to(&mut self, at: u64)
    {
        self.bits = None;
        self.position = at;
    }

    /// One past the last byte.
    pub fn end(&self) -> u64
    {
        return if self.section == 0 { self.reader.end() } else { self.size_of_section(self.section) };
    }

    /// How the template calls a place in the source.
    pub fn address(&self, at: u64) -> i128
    {
        return i128::from(at).saturating_sub(i128::from(self.view.start)).saturating_add(i128::from(self.view.base));
    }

    /// The place in the source that the template calls `address`.
    pub fn place_at(&self, address: i128) -> Result<u64, Stop>
    {
        let at = u64::try_from(address.saturating_sub(i128::from(self.view.base)).saturating_add(i128::from(self.view.start)));
        return at.map_err(|_| return self.fault(format!("{address:#X} is no place in the file")));
    }

    /// Says something to whoever runs the template.
    pub fn say(&mut self, level: Level, text: impl Into<String>)
    {
        self.is_message_open = false;
        self.add_message(level, text.into());
    }

    fn add_message(&mut self, level: Level, text: String)
    {
        if self.is_detached || self.messages.len() > MOST_MESSAGES
        {
            return;
        }
        if self.messages.len() == MOST_MESSAGES
        {
            self.messages.push(Message { level: Level::Warning, text: "there are more messages, which are left out".to_string() });
            return;
        }
        self.messages.push(Message { level, text });
    }

    /// Writes on, where a line may come in several pieces.
    pub fn write(&mut self, text: &str)
    {
        let mut lines = text.split('\n').peekable();
        while let Some(line) = lines.next()
        {
            let is_ended = lines.peek().is_some();
            if self.is_message_open
            {
                if let Some(open) = self.messages.last_mut().filter(|open| return open.text.len() < MOST_LENGTH)
                {
                    open.text.push_str(line);
                }
            }
            else if is_ended || !line.is_empty()
            {
                self.add_message(Level::Note, line.to_string());
                self.is_message_open = true;
            }
            if is_ended
            {
                self.is_message_open = false;
            }
        }
    }

    /// Says something that would otherwise be said again and again.
    pub fn warn_once(&mut self, text: &'static str)
    {
        if self.warned.insert(text)
        {
            self.say(Level::Warning, text);
        }
    }
}
