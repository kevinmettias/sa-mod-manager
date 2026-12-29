//! Working expressions out, and giving variables new values.

use super::frames::{Found, Hold};
use super::nodes::Shape;
use super::operators::{Texts, combine, turn};
use super::reading::turned;
use super::types::Kind;
use super::values::Value;
use super::{Machine, Stop};
use crate::fault::Place;
use crate::names::Name;
use crate::syntax::{BinaryOperator, Callee, Expression, ExpressionKind, PathMeaning, Scalar, TypeUse, UnaryOperator};
use std::rc::Rc;

impl<'t> Machine<'t>
{
    /// What an expression comes to. A field stays the field, so that it can be asked where it is.
    pub(super) fn evaluate(&mut self, expression: &'t Expression) -> Result<Value, Stop>
    {
        self.step(expression.place)?;
        return match &expression.kind
        {
            ExpressionKind::Whole(number) => Ok(Value::Whole(*number)),
            ExpressionKind::Real(number) => Ok(Value::Real(*number)),
            ExpressionKind::Flag(flag) => Ok(Value::Flag(*flag)),
            ExpressionKind::Character(code) => Ok(Value::Character(*code)),
            ExpressionKind::Text(text) => {
                self.pay_for(text.len())?;
                Ok(Value::text(text))
            }
            ExpressionKind::Name(name, full) => self.named(*name, *full),
            ExpressionKind::Function(_, Some(name)) => self.named(*name, None),
            ExpressionKind::Function(callee, None) => Err(self.unknown_function(*callee)),
            ExpressionKind::Here => Ok(Value::Whole(self.address(self.here()))),
            ExpressionKind::This => Ok(Value::Field(self.owner())),
            ExpressionKind::Parent => Ok(Value::Field(self.parent())),
            ExpressionKind::Binary(operator, sides) => self.binary(*operator, &sides.0, &sides.1, expression.place),
            _ => self.evaluate_rare(expression),
        };
    }

    /// The rest apart, so that nesting the ones above takes less of the stack.
    #[inline(never)]
    fn evaluate_rare(&mut self, expression: &'t Expression) -> Result<Value, Stop>
    {
        return match &expression.kind
        {
            ExpressionKind::Member(of, name) => self.member_of(of, *name, expression.place),
            ExpressionKind::Index(of, index) => self.index_into(of, index),
            ExpressionKind::Unary(operator, operand) => self.unary(*operator, operand, expression.place),
            ExpressionKind::Choice(sides) => {
                let (condition, then, otherwise) = &**sides;
                if self.is_true(condition)? { self.evaluate(then) } else { self.evaluate(otherwise) }
            }
            ExpressionKind::Assign(operator, sides) => self.assign(*operator, &sides.0, &sides.1),
            ExpressionKind::Step { target, is_up, is_before } => self.count(target, *is_up, *is_before),
            ExpressionKind::Cast(to, operand) => self.cast_to(to, operand),
            ExpressionKind::Call(callee, arguments) => self.call_with(*callee, arguments, expression.place),
            ExpressionKind::Path(number) => self.path(*number),
            ExpressionKind::ByteAt(at) => {
                let at = self.whole(at)?;
                let at = self.place_at(at)?;
                let value = self.scalar_at(at, Scalar::unsigned(1), self.endian);
                value.ok_or_else(|| return self.fault(format!("there is no byte at {:#X}", self.address(at))))
            }
            ExpressionKind::SizeOfType(of) => {
                let concrete = self.resolve(of)?;
                self.size_of_type(&concrete).map(Value::of_length)
            }
            ExpressionKind::NameOfType(of) => {
                let concrete = self.resolve(of)?;
                Ok(Value::text(self.program.names.text(concrete.label)))
            }
            ExpressionKind::SizeOf(of) => self.span_of(of).map(|(_, length)| return Value::of_length(length)),
            ExpressionKind::AddressOf(of) => self.span_of(of).map(|(at, _)| return Value::Whole(self.address(at))),
            ExpressionKind::NameOfTypeOf(of) => {
                let value = self.evaluate(of)?;
                let Value::Field(node) = value else
                {
                    return Ok(Value::text(value.kind_name()));
                };
                Ok(Value::text(self.program.names.text(self.nodes.get(node).type_name)))
            }
            ExpressionKind::ParentOf(of) => {
                let value = self.evaluate(of)?;
                let Value::Field(node) = self.value_behind(&value) else
                {
                    return Err(self.fault(format!("{} stands in no structure", value.kind_name())));
                };
                Ok(Value::Field(self.parent_of(node)))
            }
            ExpressionKind::Exists(of) => {
                let found = self.attempt(|machine| return machine.evaluate(of))?;
                Ok(Value::Flag(found.is_ok()))
            }
            ExpressionKind::FunctionExists(callee) => {
                Ok(Value::Flag(!matches!(self.program.callees.get(*callee), None | Some(Callee::Unknown(_)))))
            }
            ExpressionKind::List(entries) => self.list(entries),
            ExpressionKind::Sequence(parts) => {
                let mut last = Value::Nothing;
                for part in parts
                {
                    last = self.evaluate(part)?;
                }
                Ok(last)
            }
            _ => Ok(Value::Nothing),
        };
    }

    /// The value of an expression, without the field or variable it came from.
    pub(super) fn plain_of(&mut self, expression: &'t Expression) -> Result<Value, Stop>
    {
        let value = self.evaluate(expression)?;
        self.place = expression.place;
        return self.plain(value);
    }

    pub(super) fn whole(&mut self, expression: &'t Expression) -> Result<i128, Stop>
    {
        let value = self.plain_of(expression)?;
        return value.whole().ok_or_else(|| return self.fault(format!("a number is needed here, but this is {}", value.kind_name())));
    }

    pub(super) fn is_true(&mut self, expression: &'t Expression) -> Result<bool, Stop>
    {
        return Ok(self.plain_of(expression)?.is_true());
    }

    fn texts(&self) -> Texts
    {
        return if self.is_template() { Texts::ToZero } else { Texts::WithoutEnd };
    }

    fn named(&mut self, name: Name, full: Option<Name>) -> Result<Value, Stop>
    {
        let found = self.find_in_space(name, full);
        if let Some(found) = found
        {
            return Ok(self.value_of_found(found));
        }
        if let Some((id, index)) = self.program.entries.get(&name)
        {
            return self.entry(*id, *index);
        }
        if let Some(constant) = self.constants.get(&name)
        {
            return Ok(constant.clone());
        }
        return Err(self.fault(format!("there is no variable or field `{}` here", self.program.names.text(name))));
    }

    fn path(&mut self, number: usize) -> Result<Value, Stop>
    {
        return match self.program.paths.get(number)
        {
            Some(PathMeaning::Entry(id, index)) => self.entry(*id, *index),
            Some(PathMeaning::Variable(name)) => self.named(*name, None),
            Some(PathMeaning::Unknown(path)) => Err(self.fault(format!("there is nothing called `{path}`"))),
            None => Ok(Value::Nothing),
        };
    }

    fn list(&mut self, entries: &'t [Expression]) -> Result<Value, Stop>
    {
        let mut list = Vec::with_capacity(entries.len());
        for entry in entries
        {
            let value = self.plain_of(entry)?;
            if matches!(value, Value::Row(_) | Value::Rest(_))
            {
                return Err(self.fault("a list cannot be in a list"));
            }
            list.push(value);
        }
        self.pay_for(list.len().saturating_mul(size_of::<Value>()))?;
        return Ok(Value::Row(Rc::new(list)));
    }

    fn binary(&mut self, operator: BinaryOperator, left: &'t Expression, right: &'t Expression, place: Place) -> Result<Value, Stop>
    {
        let left = self.plain_of(left)?;
        // The other side is not looked at when it changes nothing, and may not even exist.
        match (operator, left.is_true())
        {
            (BinaryOperator::And, false) => return Ok(Value::Flag(false)),
            (BinaryOperator::Or, true) => return Ok(Value::Flag(true)),
            _ => {}
        }
        let right = self.plain_of(right)?;
        self.place = place;
        return self.combined(operator, &left, &right);
    }

    pub(super) fn combined(&mut self, operator: BinaryOperator, left: &Value, right: &Value) -> Result<Value, Stop>
    {
        let made = combine(operator, left, right, self.texts()).map_err(|message| return self.fault(message))?;
        if let Value::Text(text) = &made
        {
            self.pay_for(text.len())?;
        }
        return Ok(made);
    }

    fn unary(&mut self, operator: UnaryOperator, operand: &'t Expression, place: Place) -> Result<Value, Stop>
    {
        if operator == UnaryOperator::Follow
        {
            let value = self.evaluate(operand)?;
            let target = if let Value::Field(node) = value { self.nodes.get(node).children.first().copied() } else { None };
            return target.map(Value::Field).ok_or_else(|| return self.fault("this points at nothing"));
        }
        let value = self.plain_of(operand)?;
        self.place = place;
        return turn(operator, &value).map_err(|message| return self.fault(message));
    }

    fn member_of(&mut self, of: &'t Expression, name: Name, place: Place) -> Result<Value, Stop>
    {
        let value = self.evaluate(of)?;
        self.place = place;
        let found = self.member_of_value(&value, name)?;
        return Ok(self.value_of_found(found));
    }

    pub(super) fn member_of_value(&self, value: &Value, name: Name) -> Result<Found, Stop>
    {
        let text = self.program.names.text(name);
        let Value::Field(node) = self.value_behind(value) else
        {
            return Err(self.fault(format!("{} has no member `{text}`", value.kind_name())));
        };
        return self.member(node, name).ok_or_else(|| {
            let owner = self.program.names.text(self.nodes.get(node).type_name);
            return self.fault(format!("`{owner}` has no member `{text}` here"));
        });
    }

    /// `x[i]`. In a template several fields of one name are an array too.
    pub(super) fn index_into(&mut self, of: &'t Expression, index: &'t Expression) -> Result<Value, Stop>
    {
        let at = self.whole(index)?;
        let named = match &of.kind
        {
            ExpressionKind::Name(name, _) if self.is_template() => self.find(*name).map(|found| return (found, *name)),
            ExpressionKind::Member(owner, name) if self.is_template() => {
                let owner = self.evaluate(owner)?;
                self.place = of.place;
                Some((self.member_of_value(&owner, *name)?, *name))
            }
            _ => None,
        };
        let value = match named
        {
            Some((found, name)) => {
                if let Some(value) = self.duplicate(found, name, at)?
                {
                    return Ok(value);
                }
                self.value_of_found(found)
            }
            None => self.evaluate(of)?,
        };
        self.place = index.place;
        return self.entry_of(&value, at);
    }

    /// Field number `index` of those that have one name, when there are several.
    fn duplicate(&mut self, found: Found, name: Name, index: i128) -> Result<Option<Value>, Stop>
    {
        let Found::Field(last) = found else
        {
            return Ok(None);
        };
        // Of several arrays with one name the last is the one that is meant.
        if matches!(self.nodes.get(last).shape, Shape::List | Shape::Row { .. } | Shape::Text { .. })
        {
            return Ok(None);
        }
        let wanted = usize::try_from(index).unwrap_or(usize::MAX);
        let (own, count) = self.nodes.child_among(self.nodes.get(last).parent, name, wanted);
        let is_group = matches!(self.nodes.get(last).shape, Shape::Group);
        if count < 2 && !is_group
        {
            return Ok(None);
        }
        let text = self.program.names.text(name);
        return own.map(|node| return Some(Value::Field(node))).ok_or_else(|| return self.fault(format!("there is no `{text}[{index}]`; there are {count}")));
    }

    /// `value` as a plain type keeps it.
    pub(crate) fn cast(&mut self, value: Value, scalar: Scalar) -> Result<Value, Stop>
    {
        let value = self.plain(value)?;
        let refused = |machine: &Self| return machine.fault(format!("{} is no number", value.kind_name()));
        if let Value::Text(text) = &value
        {
            // A text of one character is that character, and nothing else is.
            let first = text.first().copied().unwrap_or_default();
            if text.len() > 1 && !scalar.is_character()
            {
                return Err(refused(self));
            }
            return Ok(if scalar.is_character() { Value::Character(u32::from(first)) } else { Value::Whole(i128::from(first)) });
        }
        return match scalar
        {
            Scalar::Flag => Ok(Value::Flag(value.is_true())),
            #[expect(clippy::cast_possible_truncation, reason = "a number of this width is what is asked for")]
            Scalar::Real { bytes } => value.real().map(|number| return Value::Real(if bytes < 8 { f64::from(number as f32) } else { number })).ok_or_else(|| return refused(self)),
            Scalar::Character { bytes } => {
                let kept = value.whole().map(|number| return Scalar::unsigned(bytes).wrap(number));
                kept.and_then(|code| return u32::try_from(code).ok()).map(Value::Character).ok_or_else(|| return refused(self))
            }
            Scalar::Whole { .. } => value.whole().map(|number| return Value::Whole(scalar.wrap(number))).ok_or_else(|| return refused(self)),
        };
    }

    fn cast_to(&mut self, to: &'t TypeUse, operand: &'t Expression) -> Result<Value, Stop>
    {
        let concrete = self.resolve(to)?;
        let value = self.evaluate(operand)?;
        self.place = operand.place;
        let hold = self.hold_of(&concrete)?;
        if matches!(concrete.kind, Kind::Group(..) | Kind::Bits(..))
        {
            return Err(self.fault("nothing can be turned into a structure"));
        }
        let made = self.held(value, &hold)?;
        if to.endian.is_none_or(|endian| return endian == self.view.endian)
        {
            return Ok(made);
        }
        // `be u32(x)` turns a number round that was read in the order of the file.
        return Ok(match hold
        {
            Hold::Plain(scalar) => turned(&made, scalar),
            Hold::Entry(id, scalar) => Value::Entry(id, turned(&made, scalar).whole().unwrap_or_default()),
            _ => made,
        });
    }

    fn unknown_function(&self, callee: usize) -> Stop
    {
        let name = if let Some(Callee::Unknown(name)) = self.program.callees.get(callee) { name } else { "" };
        return self.fault(format!("there is no function `{name}`"));
    }
}
