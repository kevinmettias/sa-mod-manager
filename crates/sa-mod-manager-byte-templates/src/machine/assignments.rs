//! Giving variables, fields and list entries another value.

use super::frames::{Found, Hold};
use super::nodes::{NodeId, Shape};
use super::values::Value;
use super::{Machine, Stop};
use crate::syntax::{BinaryOperator, Expression, ExpressionKind, PathMeaning, Role, Scalar};
use std::rc::Rc;

/// What can be given a new value.
#[derive(Clone, Copy, Debug)]
enum Target
{
    Found(Found),
    /// One entry of a list or one character of a text.
    Entry(Found, usize),
    Here,
}

impl<'t> Machine<'t>
{
    fn target(&mut self, expression: &'t Expression) -> Result<Target, Stop>
    {
        return match &expression.kind
        {
            ExpressionKind::Here => Ok(Target::Here),
            ExpressionKind::Name(name, full) => {
                let found = self.find_in_space(*name, *full);
                let found = found.ok_or_else(|| return self.fault(format!("there is no variable `{}` here", self.program.names.text(*name))))?;
                Ok(Target::Found(self.behind(found)))
            }
            ExpressionKind::Path(number) => {
                let found = match self.program.paths.get(*number)
                {
                    Some(PathMeaning::Variable(name)) => self.find(*name),
                    _ => None,
                };
                found.map(Target::Found).ok_or_else(|| return self.fault("this is no variable"))
            }
            ExpressionKind::Member(of, name) => {
                let value = self.evaluate(of)?;
                let found = self.member_of_value(&value, *name)?;
                Ok(Target::Found(self.behind(found)))
            }
            ExpressionKind::Index(of, index) => {
                let at = self.whole(index)?;
                let at = usize::try_from(at).map_err(|_| return self.fault(format!("there is no entry {at}")))?;
                match self.target(of)?
                {
                    Target::Found(found) => Ok(Target::Entry(found, at)),
                    _ => Err(self.fault("only an entry of a list can be given a value here")),
                }
            }
            _ => Err(self.fault("only a variable can be given a value")),
        };
    }

    /// The variable or field that a parameter stands for.
    fn behind(&self, found: Found) -> Found
    {
        let Found::Variable(frame, index) = found else
        {
            return found;
        };
        let variable = self.frames.get(frame).and_then(|frame| return frame.variable(index));
        return match variable.map(|variable| return (&variable.value, &variable.hold))
        {
            Some((Value::Variable(frame, index), _)) => self.behind(Found::Variable(*frame, *index)),
            // A variable that holds a structure of its own can be given another one.
            Some((Value::Field(node), Hold::Reference)) => Found::Field(*node),
            _ => found,
        };
    }

    /// What is handed to a function that may change it.
    pub(super) fn reference(&mut self, expression: &'t Expression) -> Result<Value, Stop>
    {
        if matches!(expression.kind, ExpressionKind::Name(..) | ExpressionKind::Member(..))
        {
            let target = self.attempt(|machine| return machine.target(expression))?;
            match target
            {
                Ok(Target::Found(Found::Variable(frame, index))) => return Ok(Value::Variable(frame, index)),
                Ok(Target::Found(Found::Field(node))) => return Ok(Value::Field(node)),
                _ => {}
            }
        }
        return self.evaluate(expression);
    }

    fn read_target(&mut self, target: Target) -> Result<Value, Stop>
    {
        return match target
        {
            Target::Here => Ok(Value::Whole(self.address(self.here()))),
            Target::Found(found) => {
                let value = self.value_of_found(found);
                self.plain(value)
            }
            Target::Entry(found, index) => {
                let value = self.value_of_found(found);
                self.entry_of(&value, i128::try_from(index).unwrap_or(i128::MAX))
            }
        };
    }

    pub(super) fn assign(&mut self, operator: Option<BinaryOperator>, target: &'t Expression, value: &'t Expression) -> Result<Value, Stop>
    {
        let given = self.evaluate(value)?;
        let place = target.place;
        let target = self.target(target)?;
        self.place = place;
        let Some(operator) = operator else
        {
            self.store(target, given.clone())?;
            return Ok(given);
        };
        let before = self.read_target(target)?;
        let given = self.plain(given)?;
        let made = self.combined(operator, &before, &given)?;
        self.store(target, made.clone())?;
        return Ok(made);
    }

    pub(super) fn count(&mut self, target: &'t Expression, is_up: bool, is_before: bool) -> Result<Value, Stop>
    {
        let target = self.target(target)?;
        let before = self.read_target(target)?;
        let operator = if is_up { BinaryOperator::Add } else { BinaryOperator::Subtract };
        let after = self.combined(operator, &before, &Value::Whole(1))?;
        self.store(target, after.clone())?;
        return Ok(if is_before { after } else { before });
    }

    /// Gives a variable that a function was handed a new value.
    pub(crate) fn store_behind(&mut self, variable: &Value, given: Value) -> Result<(), Stop>
    {
        return match variable
        {
            Value::Variable(frame, index) => {
                let found = self.behind(Found::Variable(*frame, *index));
                self.store(Target::Found(found), given)
            }
            Value::Field(node) => self.store(Target::Found(Found::Field(*node)), given),
            _ => Err(self.fault("only a variable can be given a value")),
        };
    }

    fn store(&mut self, target: Target, given: Value) -> Result<(), Stop>
    {
        return match target
        {
            Target::Here => {
                let given = self.plain(given)?;
                let address = given.whole().ok_or_else(|| return self.fault(format!("{} is no place", given.kind_name())))?;
                self.bits = None;
                self.position = self.place_at(address)?;
                Ok(())
            }
            Target::Found(Found::Variable(frame, index)) => {
                let known = self.frames.get(frame).and_then(|frame| return frame.variable(index)).filter(|variable| return variable.role != Role::Constant);
                let Some(hold) = known.map(|variable| return variable.hold.clone()) else
                {
                    return Err(self.fault("a constant cannot be given another value"));
                };
                let given = self.held(given, &hold)?;
                if let Some(variable) = self.frames.get_mut(frame).and_then(|frame| return frame.variable_mut(index))
                {
                    variable.value = given;
                }
                Ok(())
            }
            Target::Found(Found::Kept(node, index)) => {
                let given = self.held(given, &Hold::Anything)?;
                if let Some((_, value)) = self.nodes.extra(node).variables.get_mut(index)
                {
                    *value = given;
                }
                Ok(())
            }
            Target::Found(Found::Field(node)) => self.store_in_field(node, given),
            Target::Entry(found, index) => self.store_entry(found, index, given),
        };
    }

    /// Whether what is given to a field goes into bytes: those of a section, or of the file when it may be changed.
    fn is_kept_in_bytes(&self, node: NodeId) -> bool
    {
        let own = self.nodes.get(node);
        return own.section != 0 || (self.options.may_change && !own.is_detached);
    }

    /// Without leave to change the file only a field that is nowhere but in the template can be changed.
    fn store_in_field(&mut self, node: NodeId, given: Value) -> Result<(), Stop>
    {
        if self.is_kept_in_bytes(node)
        {
            return self.store_in_bytes(node, given);
        }
        if !self.nodes.get(node).is_detached
        {
            self.warn_once("the template would write into the file here, which is left out");
            return Ok(());
        }
        let hold = match self.nodes.get(node).shape
        {
            Shape::Plain(scalar, _) => Hold::Plain(scalar),
            Shape::Entry { id, scalar, .. } => Hold::Entry(id.0, scalar),
            Shape::Text { .. } => Hold::Text,
            Shape::Bits(field) => Hold::Plain(field.scalar),
            _ => Hold::Anything,
        };
        let given = self.held(given, &hold)?;
        self.nodes.extra(node).value = Some(given);
        return Ok(());
    }

    fn store_in_bytes(&mut self, node: NodeId, given: Value) -> Result<(), Stop>
    {
        let own = self.nodes.get(node);
        let at = own.at;
        if matches!(own.shape, Shape::Bits(_)) && own.section == 0
        {
            return Err(self.fault("a part of a number cannot be written into the file yet; write the whole number"));
        }
        let (Shape::Plain(scalar, endian) | Shape::Entry { scalar, endian, .. }) = own.shape else
        {
            let mut bytes = self.raw_bytes(&given)?;
            bytes.truncate(usize::try_from(self.nodes.get(node).length).unwrap_or(usize::MAX));
            return self.write_to_section(self.nodes.get(node).section, at, &bytes);
        };
        let given = self.cast(given, scalar)?;
        return self.write_scalar(node, at, &given, scalar, endian);
    }

    fn store_entry(&mut self, found: Found, index: usize, given: Value) -> Result<(), Stop>
    {
        let scalar = match found
        {
            Found::Variable(frame, own) => match self.frames.get(frame).and_then(|frame| return frame.variable(own)).map(|variable| return &variable.hold)
            {
                Some(Hold::Row(scalar)) => Some(*scalar),
                _ => None,
            },
            _ => None,
        };
        let given = match scalar
        {
            Some(scalar) => self.cast(given, scalar)?,
            None => self.plain(given)?,
        };
        if matches!(given, Value::Row(_) | Value::Rest(_) | Value::Field(_))
        {
            return Err(self.fault(format!("{} cannot be an entry of a list", given.kind_name())));
        }
        if let Found::Field(node) = found
        {
            let own = self.nodes.get(node);
            let (at, length) = (own.at, own.length);
            let is_kept_in_bytes = self.is_kept_in_bytes(node);
            let entry = match own.shape
            {
                Shape::Row { scalar, endian, .. } if is_kept_in_bytes => Some((scalar, endian)),
                Shape::Text { bytes, .. } if is_kept_in_bytes => Some((Scalar::Character { bytes }, self.endian)),
                _ => None,
            };
            if let Some((scalar, endian)) = entry
            {
                let from = u64::try_from(index).unwrap_or(u64::MAX).saturating_mul(scalar.length());
                if from >= length
                {
                    return Err(self.fault(format!("there is no entry {index} that could be given a value")));
                }
                let given = self.cast(given, scalar)?;
                return self.write_scalar(node, at.saturating_add(from), &given, scalar, endian);
            }
            if !self.nodes.get(node).is_detached
            {
                self.warn_once("the template would write into the file here, which is left out");
                return Ok(());
            }
        }
        let place = match found
        {
            Found::Variable(frame, own) => self.frames.get_mut(frame).and_then(|frame| return frame.variable_mut(own)).map(|variable| return &mut variable.value),
            Found::Kept(node, own) => self.nodes.extra(node).variables.get_mut(own).map(|(_, value)| return value),
            Found::Field(node) => self.nodes.extra(node).value.as_mut(),
        };
        let mut copied = 0;
        let stored = match place
        {
            Some(Value::Row(row)) => {
                copied = if Rc::strong_count(row) > 1 { row.len().saturating_mul(size_of::<Value>()) } else { 0 };
                Rc::make_mut(row).get_mut(index).map(|own| *own = given)
            }
            Some(Value::Text(text)) => {
                copied = if Rc::strong_count(text) > 1 { text.len() } else { 0 };
                let byte = given.whole().and_then(|number| return u8::try_from(number & 0xFF).ok()).unwrap_or_default();
                let text = Rc::make_mut(text);
                // A text grows where a character is put right behind it.
                if index == text.len() && index < super::MOST_LENGTH
                {
                    text.push(0);
                }
                text.get_mut(index).map(|own| *own = byte)
            }
            _ => None,
        };
        self.pay_for(copied)?;
        return stored.ok_or_else(|| return self.fault(format!("there is no entry {index} that could be given a value")));
    }
}
