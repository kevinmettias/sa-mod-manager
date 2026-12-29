//! What a field holds, and what is in it.

use super::frames::{Found, FrameKind, Hold};
use super::nodes::{NodeId, Nodes, Shape};
use super::reading::decode;
use super::values::Value;
use super::{MOST_LENGTH, Machine, Stop};
use crate::names::Name;
use crate::syntax::{Expression, ExpressionKind, Scalar};
use std::rc::Rc;

/// In a structure with more members than this nobody looks into those that are shown inline.
const MOST_INLINE: usize = 64;
/// The most entries of a list that are written into a text.
const MOST_LISTED: usize = 64;

impl<'t> Machine<'t>
{
    /// The structure that the template speaks of as `this`.
    pub(crate) fn this(&self) -> NodeId
    {
        return self.owner();
    }

    pub(crate) fn has_member(&self, node: NodeId, name: Name) -> bool
    {
        return self.member(node, name).is_some();
    }

    /// Whether the template said how the field is shown.
    pub(crate) fn has_own_text(&self, node: NodeId) -> bool
    {
        return self.format_of(node).is_some() || self.nodes.get(node).extra.as_ref().is_some_and(|extra| return extra.shown.is_some());
    }

    /// Whether a field is made of others and has no value by itself.
    pub(crate) fn is_group(&self, node: NodeId) -> bool
    {
        let node = self.nodes.get(node);
        return matches!(node.shape, Shape::Group | Shape::List) && node.extra.as_ref().is_none_or(|extra| return extra.value.is_none());
    }

    /// A value without what is between it and what it says: a variable, a field.
    pub(crate) fn plain(&mut self, value: Value) -> Result<Value, Stop>
    {
        return match value
        {
            Value::Field(node) => self.value_of(node),
            Value::Variable(frame, index) => {
                let value = self.value_of_found(Found::Variable(frame, index));
                if matches!(value, Value::Variable(..)) { Ok(Value::Nothing) } else { self.plain(value) }
            }
            other => Ok(other),
        };
    }

    /// What a field holds. A structure stays what it is.
    pub(crate) fn value_of(&mut self, id: NodeId) -> Result<Value, Stop>
    {
        return self.where_it_is(id, |machine| return machine.value_here(id));
    }

    fn value_here(&mut self, id: NodeId) -> Result<Value, Stop>
    {
        let node = self.nodes.get(id);
        if let Some(value) = node.extra.as_ref().and_then(|extra| return extra.value.as_ref())
        {
            return Ok(value.clone());
        }
        let (at, length) = (node.at, node.length);
        let value = match node.shape
        {
            Shape::Group | Shape::List => return Ok(Value::Field(id)),
            Shape::Bits(field) => return Ok(field.meaning()),
            Shape::Plain(scalar, endian) | Shape::Pointer { scalar, endian, .. } => self.scalar_at(at, scalar, endian),
            Shape::Entry { id, scalar, endian } => {
                self.scalar_at(at, scalar, endian).and_then(|value| return value.whole()).map(|value| return Value::Entry(id.0, value))
            }
            Shape::Text { kind, bytes, .. } => {
                let raw = self.bytes_in_file(at, length)?;
                return Ok(match bytes
                {
                    1 if self.is_template() => Value::Text(Rc::new(raw)),
                    1 => {
                        let used = raw.iter().rposition(|byte| return *byte != 0).map_or(0, |last| return last.saturating_add(1));
                        Value::text(raw.get(..used).unwrap_or_default())
                    }
                    _ => Value::text(kind.decode(&raw)),
                });
            }
            Shape::Bytes => return Ok(Value::Text(Rc::new(self.bytes_in_file(at, length)?))),
            Shape::Row { scalar, endian, count } => {
                let raw = self.bytes_in_file(at, length)?;
                if self.is_template() && scalar.length() == 1
                {
                    return Ok(Value::Text(Rc::new(raw)));
                }
                self.pay_for(usize::try_from(count).unwrap_or(usize::MAX).saturating_mul(size_of::<Value>()))?;
                let width = usize::try_from(scalar.length()).unwrap_or(1).max(1);
                return Ok(Value::Row(Rc::new(raw.chunks_exact(width).map(|entry| return decode(entry, scalar, endian)).collect())));
            }
        };
        return value.ok_or_else(|| return self.fault(format!("nothing can be read at {:#X} any more", self.address(at))));
    }

    fn bytes_in_file(&mut self, at: u64, length: u64) -> Result<Vec<u8>, Stop>
    {
        let wanted = usize::try_from(length).ok().filter(|length| return *length <= MOST_LENGTH);
        let Some(wanted) = wanted else
        {
            return Err(self.fault(format!("{length} bytes are too many for one value of the template")));
        };
        self.pay_for_reading(length)?;
        return self.bytes_at(at, wanted).ok_or_else(|| return self.fault(format!("{length} bytes cannot be read at {:#X}", self.address(at))));
    }

    /// The bytes of a value just as they are.
    pub(crate) fn raw_bytes(&mut self, value: &Value) -> Result<Vec<u8>, Stop>
    {
        if let Value::Field(id) = value
        {
            let node = self.nodes.get(*id);
            if !node.is_detached
            {
                let (at, length) = (node.at, node.length);
                return self.where_it_is(*id, |machine| return machine.bytes_in_file(at, length));
            }
        }
        let plain = self.plain(value.clone())?;
        if let Value::Row(row) = &plain
        {
            let byte = |value: &Value| return value.whole().and_then(|number| return u8::try_from(number & 0xFF).ok()).unwrap_or_default();
            return Ok(row.iter().map(byte).collect());
        }
        return plain.bytes().map(|bytes| return bytes.into_owned()).ok_or_else(|| return self.fault(format!("{} is no row of bytes", plain.kind_name())));
    }

    /// What `parent` speaks of. In a function it is the structure that asked for the function.
    pub(super) fn parent(&self) -> NodeId
    {
        let is_function = self.frames.last().is_some_and(|frame| return frame.kind == FrameKind::Function);
        return if is_function { self.owner() } else { self.parent_of(self.owner()) };
    }

    /// The structure that a field stands in. An array around it is none.
    pub(crate) fn parent_of(&self, node: NodeId) -> NodeId
    {
        let mut parent = self.nodes.get(node).parent;
        while parent != Nodes::ROOT && matches!(self.nodes.get(parent).shape, Shape::List | Shape::Pointer { .. })
        {
            parent = self.nodes.get(parent).parent;
        }
        return parent;
    }

    /// A field or variable in the structure `node`.
    pub(super) fn member(&self, node: NodeId, name: Name) -> Option<Found>
    {
        if let Some(child) = self.nodes.child(node, name)
        {
            return Some(Found::Field(child));
        }
        let own = self.nodes.get(node);
        if let Shape::Pointer { .. } = own.shape
        {
            return own.children.first().and_then(|target| return self.member(*target, name));
        }
        // What is shown as if it stood here can be asked for here.
        let is_inline = |child: &&NodeId| return self.nodes.get(**child).extra.as_ref().is_some_and(|extra| return extra.is_inline);
        if own.children.len() <= MOST_INLINE
        {
            if let Some(found) = own.children.iter().filter(is_inline).find_map(|child| return self.member(*child, name))
            {
                return Some(found);
            }
        }
        let kept = own.extra.as_ref().and_then(|extra| return extra.variables.iter().rposition(|(own, _)| return *own == name));
        if let Some(index) = kept
        {
            return Some(Found::Kept(node, index));
        }
        // It may be one that is still being read.
        return self.frames.iter().enumerate().rev().filter(|(_, frame)| return frame.node == node).find_map(|(number, frame)| {
            let index = frame.all().position(|(own, _)| return own == name)?;
            return Some(Found::Variable(number, index));
        });
    }

    /// Entry `index` of whatever can have entries.
    pub(super) fn entry_of(&mut self, value: &Value, index: i128) -> Result<Value, Stop>
    {
        let missing = |machine: &Self, count: usize| return machine.fault(format!("there is no entry {index}; there are {count}"));
        let at = usize::try_from(index).ok();
        return match value
        {
            Value::Text(text) => {
                // A text of a template has a zero behind its end.
                let byte = at.and_then(|at| return text.get(at).copied().or_else(|| return (self.is_template() && at == text.len()).then_some(0)));
                byte.map(|byte| return Value::Character(u32::from(byte))).ok_or_else(|| return missing(self, text.len()))
            }
            Value::Row(row) | Value::Rest(row) => at.and_then(|at| return row.get(at).cloned()).ok_or_else(|| return missing(self, row.len())),
            Value::Field(node) => self.entry_of_field(*node, index),
            Value::Variable(..) => {
                let plain = self.plain(value.clone())?;
                self.entry_of(&plain, index)
            }
            other => Err(self.fault(format!("{} has no entries", other.kind_name()))),
        };
    }

    fn entry_of_field(&mut self, id: NodeId, index: i128) -> Result<Value, Stop>
    {
        return self.where_it_is(id, |machine| return machine.entry_here(id, index));
    }

    fn entry_here(&mut self, id: NodeId, index: i128) -> Result<Value, Stop>
    {
        let node = self.nodes.get(id);
        let has_own_value = node.extra.as_ref().is_some_and(|extra| return extra.value.is_some());
        let wide = u64::try_from(index).ok();
        let missing = |machine: &Self, count: u64| return machine.fault(format!("there is no entry {index}; there are {count}"));
        match node.shape
        {
            Shape::Row { scalar, endian, count } if !has_own_value => {
                let at = wide.filter(|wide| return *wide < count).map(|wide| return node.at.saturating_add(wide.saturating_mul(scalar.length())));
                let value = at.and_then(|at| return self.scalar_at(at, scalar, endian));
                return value.ok_or_else(|| return missing(self, count));
            }
            Shape::Text { bytes, kind, .. } if !has_own_value => {
                let endian = if kind == sa_mod_manager_byte_editing::values::TextKind::Utf16Big { sa_mod_manager_byte_editing::values::Endian::Big } else { sa_mod_manager_byte_editing::values::Endian::Little };
                let count = node.length.checked_div(u64::from(bytes)).unwrap_or_default();
                let at = wide.filter(|wide| return *wide < count).map(|wide| return node.at.saturating_add(wide.saturating_mul(u64::from(bytes))));
                let value = at.and_then(|at| return self.scalar_at(at, Scalar::Character { bytes }, endian));
                return value.ok_or_else(|| return missing(self, count));
            }
            Shape::Pointer { .. } if !node.children.is_empty() => {
                let target = node.children.first().copied().unwrap_or(id);
                return self.entry_of_field(target, index);
            }
            _ => {}
        }
        let is_list = matches!(node.shape, Shape::List | Shape::Group);
        let count = node.children.len();
        if is_list
        {
            let child = usize::try_from(index).ok().and_then(|index| return node.children.get(index)).copied();
            return child.map(Value::Field).ok_or_else(|| return missing(self, u64::try_from(count).unwrap_or(u64::MAX)));
        }
        // The first of one thing is the thing.
        let value = self.value_of(id)?;
        return if index == 0 && !matches!(value, Value::Text(_) | Value::Row(_)) { Ok(Value::Field(id)) } else { self.entry_of(&value, index) };
    }

    /// Where something is and how many bytes it takes. The place of a variable is nowhere.
    pub(super) fn span_of(&mut self, expression: &'t Expression) -> Result<(u64, u64), Stop>
    {
        if let ExpressionKind::Here = expression.kind
        {
            return Ok((self.view.start, self.size()));
        }
        if let ExpressionKind::Index(base, _) = &expression.kind
        {
            if let Some(Hold::Row(scalar)) = self.hold_of_name(base)
            {
                return Ok((0, scalar.length()));
            }
        }
        if let ExpressionKind::Index(base, index) = &expression.kind
        {
            // One value of a row is no field, but it stands somewhere.
            let base = self.evaluate(base)?;
            if let Value::Field(node) = base
            {
                let own = self.nodes.get(node);
                let width = match own.shape
                {
                    Shape::Row { scalar, .. } => scalar.length(),
                    Shape::Text { bytes, .. } => u64::from(bytes),
                    _ => 0,
                };
                if width > 0
                {
                    let at = own.at;
                    let index = self.whole(index)?;
                    let index = u64::try_from(index).map_err(|_| return self.fault(format!("there is no entry {index}")))?;
                    return Ok((at.saturating_add(index.saturating_mul(width)), width));
                }
            }
        }
        let hold = self.hold_of_name(expression);
        if let Some(Hold::Plain(scalar) | Hold::Entry(_, scalar)) = hold
        {
            return Ok((0, scalar.length()));
        }
        let value = self.evaluate(expression)?;
        let (at, length) = self.span_of_value(&value)?;
        return Ok((at, if let (Some(Hold::Row(scalar)), Value::Row(_)) = (hold, &value) { length.saturating_mul(scalar.length()) } else { length }));
    }

    /// What kind of variable a name is, when it is one.
    fn hold_of_name(&self, expression: &Expression) -> Option<Hold>
    {
        let ExpressionKind::Name(name, _) = expression.kind else
        {
            return None;
        };
        let Found::Variable(frame, index) = self.find(name)? else
        {
            return None;
        };
        return self.frames.get(frame).and_then(|frame| return frame.variable(index)).map(|variable| return variable.hold.clone());
    }

    /// The plain type that a value is kept in, when it came from a variable or a field.
    pub(crate) fn scalar_of_value(&self, value: &Value) -> Option<Scalar>
    {
        return match value
        {
            Value::Variable(frame, index) => {
                let variable = self.frames.get(*frame)?.variable(*index)?;
                match &variable.hold
                {
                    Hold::Plain(scalar) | Hold::Entry(_, scalar) => Some(*scalar),
                    Hold::Reference => self.scalar_of_value(&variable.value),
                    _ => None,
                }
            }
            Value::Field(node) => match self.nodes.get(*node).shape
            {
                Shape::Plain(scalar, _) | Shape::Entry { scalar, .. } | Shape::Pointer { scalar, .. } => Some(scalar),
                Shape::Bits(field) => Some(field.scalar),
                _ => None,
            },
            _ => None,
        };
    }

    /// A structure that a function makes, with the members that the template speaks of.
    pub(crate) fn made_group(&mut self, members: Vec<(&str, Value)>) -> Result<Value, Stop>
    {
        let was_detached = std::mem::replace(&mut self.is_detached, true);
        let nobody = self.next_parent.replace(Nodes::ROOT);
        let made = self.add_node(super::nodes::Label::Nothing, Name::default(), 0, 0, Shape::Group);
        self.is_detached = was_detached;
        self.next_parent = nobody;
        let node = made?;
        let known = members.into_iter().filter_map(|(name, value)| return self.program.names.find(name).map(|name| return (name, value))).collect();
        self.nodes.extra(node).variables = known;
        return Ok(Value::Field(node));
    }

    pub(crate) fn span_of_value(&mut self, value: &Value) -> Result<(u64, u64), Stop>
    {
        return match value
        {
            Value::Field(id) => {
                let node = self.nodes.get(*id);
                let is_open = self.frames.iter().skip(1).any(|frame| return frame.node == *id);
                let length = if is_open && node.length == 0 && matches!(node.shape, Shape::Group) { self.here().saturating_sub(node.at) } else { node.length };
                Ok((node.at, length))
            }
            Value::Variable(..) => {
                let plain = self.value_behind(value);
                self.span_of_value(&plain)
            }
            Value::Text(text) => Ok((0, u64::try_from(text.len()).unwrap_or(u64::MAX))),
            Value::Row(row) => Ok((0, u64::try_from(row.len()).unwrap_or(u64::MAX))),
            Value::Character(_) | Value::Flag(_) => Ok((0, 1)),
            Value::Real(_) => Ok((0, 8)),
            Value::Whole(_) | Value::Entry(..) => Ok((0, 16)),
            Value::Nothing | Value::Rest(_) => Err(self.fault(format!("{} has no place and no size", value.kind_name()))),
        };
    }

    /// What a variable stands for, which may be a field.
    pub(crate) fn value_behind(&self, value: &Value) -> Value
    {
        return match value
        {
            Value::Variable(frame, index) => self.value_of_found(Found::Variable(*frame, *index)),
            other => other.clone(),
        };
    }

    /// A value as a text says it.
    pub(crate) fn shown_plainly(&mut self, value: &Value) -> String
    {
        return match value
        {
            Value::Nothing => String::new(),
            Value::Whole(number) => number.to_string(),
            Value::Real(number) => number.to_string(),
            Value::Flag(flag) => flag.to_string(),
            Value::Character(_) => String::from_utf8_lossy(&value.bytes().unwrap_or_default()).into_owned(),
            Value::Text(text) => {
                let end = if self.is_template() { text.iter().position(|byte| return *byte == 0) } else { None };
                String::from_utf8_lossy(text.get(..end.unwrap_or(text.len())).unwrap_or_default()).into_owned()
            }
            Value::Row(row) | Value::Rest(row) => {
                let listed: Vec<String> = row.iter().take(MOST_LISTED).map(|entry| return self.shown_plainly(entry)).collect();
                let more = if row.len() > MOST_LISTED { ", ..." } else { "" };
                format!("[ {}{more} ]", listed.join(", "))
            }
            Value::Entry(id, number) => {
                let id = crate::syntax::TypeId(*id);
                let name = self.enumeration(id).ok().and_then(|table| return table.name_of(*number));
                let owner = self.declaration(id).map(|declaration| return declaration.name);
                match (name, owner, self.is_template())
                {
                    (Some(name), _, true) => self.program.names.text(name).to_string(),
                    (Some(name), Some(owner), false) => format!("{}::{}", self.program.names.text(owner), self.program.names.text(name)),
                    _ => number.to_string(),
                }
            }
            Value::Field(node) => {
                self.show_now(*node);
                let shown = self.nodes.get(*node).extra.as_ref().and_then(|extra| return extra.shown.clone());
                if let Some(shown) = shown
                {
                    return shown.to_string();
                }
                match self.value_of(*node)
                {
                    Ok(Value::Field(_)) => "{ ... }".to_string(),
                    Ok(value) => self.shown_plainly(&value),
                    Err(_) => String::new(),
                }
            }
            Value::Variable(..) => {
                let behind = self.value_behind(value);
                if matches!(behind, Value::Variable(..)) { String::new() } else { self.shown_plainly(&behind) }
            }
        };
    }
}
