//! The entries of an enumeration with their values, worked out when they are first needed.

use super::frames::{Frame, FrameKind, Hold, Variable};
use super::nodes::Nodes;
use super::types::Kind;
use super::values::Value;
use super::{Machine, Stop};
use crate::names::Name;
use crate::syntax::{Role, Scalar, TypeId, TypeKind};
use sa_mod_manager_byte_editing::values::Endian;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Debug)]
pub(crate) struct EnumTable
{
    pub scalar: Scalar,
    /// Whether the numbers are kept in a structure and `scalar` only holds what comes of them.
    pub is_made: bool,
    pub endian: Option<Endian>,
    /// The first and the last value of each entry.
    pub entries: Vec<(Name, i128, i128)>,
    /// What somebody who changes the value can choose from.
    pub choices: Arc<Vec<(String, i128)>>,
    /// The entries that stand for one value.
    single: HashMap<i128, Name>,
    ranges: Vec<(Name, i128, i128)>,
}

impl EnumTable
{
    pub fn name_of(&self, value: i128) -> Option<Name>
    {
        let ranged = || return self.ranges.iter().find(|(_, from, to)| return (*from..=*to).contains(&value)).map(|(name, _, _)| return *name);
        return self.single.get(&value).copied().or_else(ranged);
    }
}

impl Machine<'_>
{
    pub(crate) fn enumeration(&mut self, id: TypeId) -> Result<Rc<EnumTable>, Stop>
    {
        if let Some(table) = self.enumerations.get(&id.0)
        {
            return Ok(Rc::clone(table));
        }
        let Some(TypeKind::Enumeration { underlying, entries }) = self.declaration(id).map(|declaration| return &declaration.kind) else
        {
            return Err(self.fault("this is no enumeration"));
        };
        let concrete = self.resolve(underlying)?;
        let (scalar, is_made) = match concrete.kind
        {
            Kind::Plain(scalar) => (scalar, false),
            Kind::Group(..) | Kind::Library(..) | Kind::Bits(..) | Kind::Entry(_) => (Scalar::signed(16), true),
            _ => return Err(self.fault("the entries of an enumeration have to be numbers")),
        };
        // One entry may speak of those before it.
        self.enter()?;
        self.open_enumerations.push((id.0, self.frames.len()));
        self.frames.push(Frame::new(FrameKind::Function, Nodes::ROOT));
        let mut worked_out = Ok(Vec::with_capacity(entries.len()));
        let mut next = 0_i128;
        for entry in entries
        {
            let from = entry.from.as_ref().map_or(Ok(next), |from| return self.whole(from));
            let to = entry.to.as_ref().map_or_else(|| return Ok(None), |to| return self.whole(to).map(Some));
            match (from, to, &mut worked_out)
            {
                (Ok(from), Ok(to), Ok(table)) => {
                    let to = to.unwrap_or(from);
                    next = to.wrapping_add(1);
                    table.push((entry.name, from, to));
                    let variable = Variable { value: Value::Whole(from), hold: Hold::Anything, role: Role::Constant };
                    if let Some(frame) = self.frame()
                    {
                        frame.declare(entry.name, variable);
                    }
                }
                (Err(stop), _, _) | (_, Err(stop), _) => {
                    worked_out = Err(stop);
                    break;
                }
                (_, _, Err(_)) => break,
            }
        }
        self.frames.pop();
        self.open_enumerations.pop();
        self.leave();
        let entries = worked_out?;
        let choices = entries.iter().map(|(name, from, _)| return (self.program.names.text(*name).to_string(), *from)).collect();
        // Of two entries with the same value the first is the one that is shown.
        let single = entries.iter().rev().filter(|(_, from, to)| return from == to).map(|(name, from, _)| return (*from, *name)).collect();
        let ranges = entries.iter().filter(|(_, from, to)| return from != to).copied().collect();
        let table = Rc::new(EnumTable { scalar, is_made, endian: concrete.endian, entries, choices: Arc::new(choices), single, ranges });
        self.enumerations.insert(id.0, Rc::clone(&table));
        return Ok(table);
    }

    /// The value of one entry, given as the template declares them.
    pub(super) fn entry(&mut self, id: TypeId, index: usize) -> Result<Value, Stop>
    {
        if let Some((_, frame)) = self.open_enumerations.iter().rev().find(|(own, _)| return *own == id.0)
        {
            let known = self.frames.get(*frame).and_then(|frame| return frame.variable(index)).map(|variable| return variable.value.clone());
            return known.ok_or_else(|| return self.fault("an entry of an enumeration can only speak of those before it"));
        }
        let table = self.enumeration(id)?;
        let value = table.entries.get(index).map(|(_, from, _)| return *from);
        return Ok(value.map_or(Value::Nothing, |value| return Value::Entry(id.0, value)));
    }
}
