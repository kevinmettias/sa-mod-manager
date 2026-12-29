//! `hex::type::Json`, which makes fields of the values that a text has in it.

use crate::machine::{Argument, Arguments, Label, Machine, NodeId, Shape, Stop, Value};
use crate::names::Name;
use sa_mod_manager_byte_editing::values::TextKind;
use std::rc::Rc;

/// A text while it is read.
struct Reading<'b>
{
    bytes: &'b [u8],
    at: usize,
    /// Where the text begins in the file, unless the pattern has it from somewhere else.
    start: Option<u64>,
    type_name: Name,
}

/// Places the values of a text of so many bytes, or of a text that was read already.
pub(super) fn place(machine: &mut Machine<'_>, label: Label, type_name: Name, given: &Arguments<'_>) -> Result<NodeId, Stop>
{
    let at = machine.position;
    let given = given.as_ref().and_then(|given| return given.first());
    let (length, text) = match given
    {
        Some(Argument::Value(Value::Text(text))) => (text.len(), Some(Rc::clone(text))),
        Some(Argument::Value(value)) => (value.whole().and_then(|length| return usize::try_from(length).ok()).unwrap_or_default(), None),
        _ => return Err(machine.fault("this type has to be given how many bytes it has")),
    };
    machine.pay_for(length)?;
    machine.take_room(u64::try_from(length).unwrap_or(u64::MAX))?;
    let node = machine.add_node(label, type_name, at, u64::try_from(length).unwrap_or(u64::MAX), Shape::Group)?;
    if machine.is_detached()
    {
        return Ok(node);
    }
    let there = machine.bytes_at(at, length).unwrap_or_default();
    let is_there = text.as_ref().is_none_or(|text| return **text == there);
    let bytes = text.map_or(there, |text| return text.to_vec());
    let mut reading = Reading { bytes: &bytes, at: 0, start: is_there.then_some(at), type_name };
    reading.skip_blank();
    match reading.next()
    {
        Some(b'{') => reading.members(machine, node)?,
        Some(b'[') => {
            machine.nodes.get_mut(node).shape = Shape::List;
            reading.entries(machine, node)?;
        }
        _ => {
            let refused = reading.refused(machine, "`{` or `[`");
            return Err(refused);
        }
    }
    return Ok(node);
}

impl Reading<'_>
{
    fn next(&self) -> Option<u8>
    {
        return self.bytes.get(self.at).copied();
    }

    fn skip_blank(&mut self)
    {
        let blank = self.bytes.iter().skip(self.at).take_while(|byte| return byte.is_ascii_whitespace()).count();
        self.at = self.at.saturating_add(blank);
    }

    fn refused(&self, machine: &Machine<'_>, expected: &str) -> Stop
    {
        return machine.fault(format!("this is no JSON: {expected} is expected at byte {} of it", self.at));
    }

    /// Goes past one mark and the blanks behind it.
    fn take(&mut self, mark: u8) -> bool
    {
        if self.next() != Some(mark)
        {
            return false;
        }
        self.at = self.at.saturating_add(1);
        self.skip_blank();
        return true;
    }

    /// A field for what stands from `from` up to here.
    fn add(&self, machine: &mut Machine<'_>, parent: NodeId, label: Label, from: usize, shape: Shape) -> Result<NodeId, Stop>
    {
        let start = self.start.map(|start| return start.saturating_add(u64::try_from(from).unwrap_or(u64::MAX)));
        let length = if start.is_some() { u64::try_from(self.at.saturating_sub(from)).unwrap_or(u64::MAX) } else { 0 };
        let at = start.unwrap_or(machine.nodes.get(parent).at);
        return machine.add_child(parent, label, self.type_name, at, length, shape);
    }

    fn members(&mut self, machine: &mut Machine<'_>, parent: NodeId) -> Result<(), Stop>
    {
        self.take(b'{');
        while !self.take(b'}')
        {
            if self.next() != Some(b'"')
            {
                return Err(self.refused(machine, "a name in quotes"));
            }
            let name = self.text(machine)?;
            self.skip_blank();
            if !self.take(b':')
            {
                return Err(self.refused(machine, "`:`"));
            }
            let name = String::from_utf8_lossy(&name).into_owned();
            // Only a name that the pattern uses has a number, and nobody asks for the others.
            let label = machine.program.names.find(&name).map_or(Label::Nothing, Label::Name);
            let node = self.value(machine, parent, label)?;
            if label == Label::Nothing
            {
                machine.nodes.extra(node).name = Some(Rc::from(name));
            }
            if !self.take(b',') && self.next() != Some(b'}')
            {
                return Err(self.refused(machine, "`,` or `}`"));
            }
        }
        return Ok(());
    }

    fn entries(&mut self, machine: &mut Machine<'_>, parent: NodeId) -> Result<(), Stop>
    {
        self.take(b'[');
        let mut index = 0_u64;
        while !self.take(b']')
        {
            self.value(machine, parent, Label::Index(index))?;
            index = index.saturating_add(1);
            if !self.take(b',') && self.next() != Some(b']')
            {
                return Err(self.refused(machine, "`,` or `]`"));
            }
        }
        return Ok(());
    }

    fn value(&mut self, machine: &mut Machine<'_>, parent: NodeId, label: Label) -> Result<NodeId, Stop>
    {
        machine.take_steps(1)?;
        let from = self.at;
        let as_text = Shape::Text { kind: TextKind::Utf8, bytes: 1, is_ended: false };
        let node = match self.next()
        {
            Some(first @ (b'{' | b'[')) => {
                let node = self.add(machine, parent, label, from, if first == b'{' { Shape::Group } else { Shape::List })?;
                machine.enter()?;
                if first == b'{' { self.members(machine, node)? } else { self.entries(machine, node)? }
                machine.leave();
                if self.start.is_some()
                {
                    machine.nodes.get_mut(node).length = u64::try_from(self.at.saturating_sub(from)).unwrap_or(u64::MAX);
                }
                node
            }
            Some(b'"') => {
                let text = self.text(machine)?;
                let node = self.add(machine, parent, label, from, as_text)?;
                machine.nodes.extra(node).value = Some(machine.made_text(text)?);
                node
            }
            _ => {
                let length = self.bytes.iter().skip(self.at).take_while(|byte| return byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.')).count();
                self.at = self.at.saturating_add(length);
                let written = std::str::from_utf8(self.bytes.get(from..self.at).unwrap_or_default()).unwrap_or_default();
                let whole = || return written.parse().ok().map(Value::Whole);
                let real = || return written.parse().ok().map(Value::Real);
                let value = match written
                {
                    "true" => Some(Value::Flag(true)),
                    "false" => Some(Value::Flag(false)),
                    "null" => Some(Value::Nothing),
                    _ => whole().or_else(real),
                };
                let Some(value) = value else
                {
                    self.at = from;
                    return Err(self.refused(machine, "a value"));
                };
                let node = self.add(machine, parent, label, from, as_text)?;
                let extra = machine.nodes.extra(node);
                extra.shown = Some(Rc::from(written));
                extra.value = Some(value);
                node
            }
        };
        self.skip_blank();
        return Ok(node);
    }

    /// What stands between two quotes, with what a `\` stands for.
    fn text(&mut self, machine: &Machine<'_>) -> Result<Vec<u8>, Stop>
    {
        let mut text = Vec::new();
        self.at = self.at.saturating_add(1);
        loop
        {
            let Some(byte) = self.next() else
            {
                return Err(self.refused(machine, "`\"`"));
            };
            self.at = self.at.saturating_add(1);
            match byte
            {
                b'"' => return Ok(text),
                b'\\' => {
                    let escaped = self.next().unwrap_or_default();
                    self.at = self.at.saturating_add(1);
                    match escaped
                    {
                        b'n' => text.push(b'\n'),
                        b't' => text.push(b'\t'),
                        b'r' => text.push(b'\r'),
                        b'b' => text.push(8),
                        b'f' => text.push(12),
                        b'u' => {
                            let digits = self.bytes.get(self.at..self.at.saturating_add(4)).and_then(|digits| return std::str::from_utf8(digits).ok());
                            let code = digits.and_then(|digits| return u32::from_str_radix(digits, 16).ok()).and_then(char::from_u32);
                            let character = code.unwrap_or(char::REPLACEMENT_CHARACTER);
                            text.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                            self.at = self.at.saturating_add(4);
                        }
                        other => text.push(other),
                    }
                }
                other => text.push(other),
            }
        }
    }
}
