//! The variables of what is running now, and finding what a name stands for.

use super::nodes::{NodeId, Nodes};
use super::types::{Argument, Concrete};
use super::values::Value;
use super::{Machine, Stop};
use crate::names::Name;
use crate::syntax::{Role, Scalar};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameKind
{
    /// A structure, a union, a bitfield, or the template itself.
    Group,
    Function,
    /// Only here to say what the parameters of a type are.
    Types,
}

/// What a variable keeps of what it is given.
#[derive(Clone, Debug)]
pub(super) enum Hold
{
    Anything,
    Plain(Scalar),
    Text,
    /// An entry of the enumeration with this number.
    Entry(u32, Scalar),
    /// A list of plain values.
    Row(Scalar),
    /// The parameter of a function that stands for a variable of another.
    Reference,
}

#[derive(Debug)]
pub(super) struct Variable
{
    pub value: Value,
    pub hold: Hold,
    pub role: Role,
}

pub(super) struct Frame<'t>
{
    pub kind: FrameKind,
    pub node: NodeId,
    /// The names stand apart, since most of the time they are what is gone through.
    names: Vec<Name>,
    variables: Vec<Variable>,
    /// Where the variables of the innermost block begin.
    block: usize,
    /// What the parameters of the type are.
    pub types: Option<Rc<Vec<(Name, Concrete<'t>)>>>,
    /// Where each member of a union begins, and the furthest any of them went.
    pub union: Option<(u64, u64)>,
    /// Whether it belongs to a whole template and to no structure of one.
    pub is_file: bool,
}

/// What a name stands for.
#[derive(Clone, Copy, Debug)]
pub(super) enum Found
{
    Variable(usize, usize),
    /// A variable that a structure had when it was done.
    Kept(NodeId, usize),
    Field(NodeId),
}

impl Frame<'_>
{
    pub fn new(kind: FrameKind, node: NodeId) -> Self
    {
        return Self { kind, node, names: Vec::new(), variables: Vec::new(), block: 0, types: None, union: None, is_file: false };
    }

    fn position(&self, name: Name) -> Option<usize>
    {
        return self.names.iter().rposition(|own| return *own == name);
    }

    pub fn declare(&mut self, name: Name, variable: Variable)
    {
        // Going through a loop again declares its variables again.
        let known = self.position(name).filter(|index| return *index >= self.block);
        if let Some(own) = known.and_then(|index| return self.variables.get_mut(index))
        {
            *own = variable;
            return;
        }
        self.names.push(name);
        self.variables.push(variable);
    }

    pub fn variable(&self, index: usize) -> Option<&Variable>
    {
        return self.variables.get(index);
    }

    pub fn variable_mut(&mut self, index: usize) -> Option<&mut Variable>
    {
        return self.variables.get_mut(index);
    }

    /// Begins a block. What it gives back ends it again.
    pub fn begin_block(&mut self) -> usize
    {
        return std::mem::replace(&mut self.block, self.names.len());
    }

    /// Ends a block. Its variables stay, since a template may ask for them later, unless
    /// they had the name of one around them, which comes back.
    pub fn end_block(&mut self, around: usize)
    {
        let begin = self.block;
        self.block = around;
        let mut index = self.names.len();
        while index > begin
        {
            index = index.saturating_sub(1);
            let name = self.names.get(index).copied();
            let is_covering = self.names.get(..begin).is_some_and(|outer| return outer.iter().any(|own| return Some(*own) == name));
            if is_covering
            {
                self.names.remove(index);
                self.variables.remove(index);
            }
        }
    }

    pub fn into_variables(self) -> Vec<(Name, Value)>
    {
        return self.names.into_iter().zip(self.variables.into_iter().map(|variable| return variable.value)).collect();
    }

    pub fn all(&self) -> impl Iterator<Item = (Name, &Variable)>
    {
        return self.names.iter().copied().zip(&self.variables);
    }
}

impl<'t> Machine<'t>
{
    pub(super) fn frame(&mut self) -> Option<&mut Frame<'t>>
    {
        return self.frames.last_mut();
    }

    /// The structure that everything placed now goes into.
    pub(super) fn owner(&self) -> NodeId
    {
        let owner = self.frames.iter().rev().find(|frame| return frame.kind == FrameKind::Group);
        return owner.map_or(Nodes::ROOT, |frame| return frame.node);
    }

    fn found_in(&self, frame: usize, name: Name) -> Option<Found>
    {
        let own = self.frames.get(frame)?;
        if let Some(index) = own.position(name)
        {
            return Some(Found::Variable(frame, index));
        }
        if own.kind != FrameKind::Group
        {
            return None;
        }
        // A structure that was read before still has the variables it had.
        let kept = || return self.nodes.get(own.node).extra.as_ref()?.variables.iter().rposition(|(own, _)| return *own == name).map(|index| return Found::Kept(own.node, index));
        return self.nodes.child(own.node, name).map(Found::Field).or_else(kept);
    }

    /// What a name stands for, seen from what is running now.
    pub(super) fn find(&self, name: Name) -> Option<Found>
    {
        let top = self.frames.len().checked_sub(1)?;
        if let Some(found) = self.found_in(top, name)
        {
            return Some(found);
        }
        // A structure of a template sees what is around it first. Everywhere else what is
        // around comes last: no language asks for it, and it is better than nothing.
        let sees_around = self.is_template() && self.frames.get(top).is_some_and(|frame| return frame.kind == FrameKind::Group);
        let around = || return (1..top).rev().find_map(|frame| return self.found_in(frame, name));
        if sees_around
        {
            return around().or_else(|| return self.found_in(0, name));
        }
        return self.found_in(0, name).or_else(around);
    }

    /// The same for a name that is used in a namespace, where it may stand for `full`.
    pub(super) fn find_in_space(&self, name: Name, full: Option<Name>) -> Option<Found>
    {
        let Some(full) = full else
        {
            return self.find(name);
        };
        let own = self.frames.len().checked_sub(1).filter(|top| return *top > 0).and_then(|top| return self.found_in(top, name));
        return own.or_else(|| return self.find(full)).or_else(|| return self.find(name));
    }

    pub(super) fn value_of_found(&self, found: Found) -> Value
    {
        let value = match found
        {
            Found::Field(node) => return Value::Field(node),
            Found::Kept(node, index) => {
                let extra = self.nodes.get(node).extra.as_ref();
                extra.and_then(|extra| return extra.variables.get(index)).map(|(_, value)| return value.clone())
            }
            Found::Variable(frame, index) => {
                self.frames.get(frame).and_then(|frame| return frame.variable(index)).map(|variable| return variable.value.clone())
            }
        };
        return match value
        {
            Some(Value::Variable(frame, index)) => self.value_of_found(Found::Variable(frame, index)),
            Some(value) => value,
            None => Value::Nothing,
        };
    }

    /// The type that a parameter stands for.
    pub(super) fn type_parameter(&self, name: Name) -> Option<Concrete<'t>>
    {
        return self.frames.iter().rev().find_map(|frame| {
            let types = frame.types.as_ref()?;
            return types.iter().find(|(own, _)| return *own == name).map(|(_, concrete)| return concrete.clone());
        });
    }

    /// `given` as a variable of this kind keeps it.
    pub(super) fn held(&mut self, given: Value, hold: &Hold) -> Result<Value, Stop>
    {
        return match hold
        {
            Hold::Anything | Hold::Reference => Ok(match given
            {
                // A structure stays one, and anything else is only its value.
                Value::Field(node) if self.is_group(node) => Value::Field(node),
                other => self.plain(other)?,
            }),
            Hold::Plain(scalar) => self.cast(given, *scalar),
            Hold::Text => {
                let given = self.plain(given)?;
                Ok(match given
                {
                    Value::Text(_) => given,
                    Value::Row(_) | Value::Field(_) => return Err(self.fault(format!("{} is no text", given.kind_name()))),
                    other => {
                        let bytes = other.bytes().map(|bytes| return bytes.into_owned());
                        Value::text(bytes.unwrap_or_else(|| return self.shown_plainly(&other).into_bytes()))
                    }
                })
            }
            Hold::Entry(id, scalar) => {
                let whole = self.cast(given, *scalar)?.whole().unwrap_or_default();
                Ok(Value::Entry(*id, whole))
            }
            Hold::Row(scalar) => {
                let given = self.plain(given)?;
                let Value::Row(list) = given else
                {
                    return Err(self.fault(format!("{} is no list", given.kind_name())));
                };
                self.pay_for(list.len().saturating_mul(size_of::<Value>()))?;
                let cast: Result<Vec<Value>, Stop> = list.iter().map(|value| return self.cast(value.clone(), *scalar)).collect();
                Ok(Value::Row(Rc::new(cast?)))
            }
        };
    }

    /// What the parameters of a type were given, for a frame.
    pub(super) fn bind(&mut self, frame: &mut Frame<'t>, parameters: &'t [crate::syntax::TypeParameter], arguments: &[Argument<'t>]) -> Result<(), Stop>
    {
        if parameters.is_empty()
        {
            return Ok(());
        }
        let mut types = Vec::new();
        for (index, parameter) in parameters.iter().enumerate()
        {
            let name = self.program.names.text(parameter.name);
            match arguments.get(index)
            {
                Some(Argument::Value(value)) if parameter.is_value => {
                    let variable = Variable { value: value.clone(), hold: Hold::Anything, role: Role::Constant };
                    frame.declare(parameter.name, variable);
                }
                Some(Argument::Type(concrete)) if !parameter.is_value => types.push((parameter.name, concrete.clone())),
                Some(Argument::Type(_)) => return Err(self.fault(format!("`{name}` has to be a value and is given a type"))),
                Some(Argument::Value(_)) => return Err(self.fault(format!("`{name}` has to be a type and is given a value"))),
                None => return Err(self.fault(format!("this type also has to be given `{name}`"))),
            }
        }
        if let Some(known) = &frame.types
        {
            types.extend(known.iter().cloned());
        }
        frame.types = Some(Rc::new(types));
        return Ok(());
    }

    /// The text that whoever runs the template gave for an `in` variable.
    pub(super) fn input(&self, name: Name, is_text: bool) -> Option<Value>
    {
        let text = self.program.names.text(name);
        let given = self.options.inputs.iter().find(|(own, _)| return own == text).map(|(_, given)| return given.clone())?;
        if is_text
        {
            return Some(Value::text(&given));
        }
        let trimmed = given.trim();
        let whole = sa_mod_manager_byte_editing::values::parse_whole(trimmed).ok().map(Value::Whole);
        let real = || return trimmed.parse().ok().map(Value::Real);
        let flag = || return trimmed.parse().ok().map(Value::Flag);
        return Some(whole.or_else(real).or_else(flag).unwrap_or_else(|| return Value::text(&given)));
    }

    /// What the `out` variables of the template hold.
    pub(super) fn outputs(&mut self) -> Vec<(String, String)>
    {
        let handed: Vec<(Name, Value)> = self
            .frames
            .first()
            .into_iter()
            .flat_map(|frame| return frame.all())
            .filter(|(_, variable)| return variable.role == Role::Output)
            .map(|(name, variable)| return (name, variable.value.clone()))
            .collect();
        let program = self.program;
        return handed.into_iter().map(|(name, value)| return (program.names.text(name).to_string(), self.shown_plainly(&value))).collect();
    }
}
