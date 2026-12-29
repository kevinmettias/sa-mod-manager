//! Many of one type, one behind the other.

use super::nodes::{Label, NodeId, Shape};
use super::placing::nothing_of;
use super::types::{Concrete, Extent, Kind};
use super::values::Value;
use super::{Flow, MOST_LENGTH, Machine, Stop};
use crate::names::Name;
use crate::syntax::{Expression, Scalar, text_kind};
use sa_mod_manager_byte_editing::values::Endian;
use std::rc::Rc;

impl<'t> Machine<'t>
{
    pub(super) fn place_many(&mut self, label: Label, of: &Concrete<'t>, extent: Extent<'t>) -> Result<(Option<NodeId>, Flow), Stop>
    {
        return self.place_array(label, of, extent, &[]);
    }

    /// An array of plain values is one field, and any other a field with one for each entry.
    pub(super) fn place_array(&mut self, label: Label, of: &Concrete<'t>, extent: Extent<'t>, arguments: &'t [Expression]) -> Result<(Option<NodeId>, Flow), Stop>
    {
        return match &of.kind
        {
            Kind::Plain(scalar) => Ok((Some(self.place_row(label, of, *scalar, extent)?), Flow::Next)),
            Kind::Padding => {
                self.next_parent = None;
                let count = self.count_plain(extent, 1)?;
                self.position = self.position.saturating_add(count);
                Ok((None, Flow::Next))
            }
            _ => self.place_list(label, of, extent, arguments).map(|(node, flow)| return (Some(node), flow)),
        };
    }

    fn place_row(&mut self, label: Label, of: &Concrete<'t>, scalar: Scalar, extent: Extent<'t>) -> Result<NodeId, Stop>
    {
        let is_among_bits = self.settle_bits(false);
        let endian = of.endian.unwrap_or(self.endian);
        let parent = self.next_parent.take();
        let count = self.count_plain(extent, scalar.length())?;
        self.next_parent = parent;
        let Some(length) = count.checked_mul(scalar.length()) else
        {
            return Err(self.fault(format!("{count} entries are more than any file has")));
        };
        let at = self.take_room(length)?;
        let shape = match scalar
        {
            Scalar::Character { bytes } => Shape::Text { kind: text_kind(bytes, endian), bytes, is_ended: false },
            _ => Shape::Row { scalar, endian, count },
        };
        let node = self.add_node(label, of.label, at, length, shape)?;
        if self.is_detached
        {
            let value = self.empty_row(scalar, count)?;
            self.nodes.extra(node).value = Some(value);
        }
        for attributes in &of.attributes
        {
            self.dress(node, attributes)?;
        }
        if is_among_bits
        {
            self.go_on_with_bits();
        }
        return Ok(node);
    }

    /// A list of `count` values that are nothing yet. One of characters is a text.
    pub(super) fn empty_row(&mut self, scalar: Scalar, count: u64) -> Result<Value, Stop>
    {
        let count = usize::try_from(count).ok().filter(|count| return *count <= MOST_LENGTH);
        let Some(count) = count else
        {
            return Err(self.limit(format!("a list in the template is longer than {MOST_LENGTH}")));
        };
        if scalar.is_character() || (self.is_template() && scalar.length() == 1)
        {
            self.pay_for(count)?;
            return Ok(Value::Text(Rc::new(vec![0; count])));
        }
        self.pay_for(count.saturating_mul(size_of::<Value>()))?;
        return Ok(Value::Row(Rc::new(vec![nothing_of(scalar); count])));
    }

    /// How many plain values of `width` bytes an array has.
    fn count_plain(&mut self, extent: Extent<'t>, width: u64) -> Result<u64, Stop>
    {
        return match extent
        {
            Extent::Count(count) => Ok(count),
            Extent::Open if self.is_detached => Ok(0),
            Extent::Open => {
                let bytes = u8::try_from(width).unwrap_or(1).max(1);
                Ok(self.length_to_zero(self.position, bytes)?.checked_div(width).unwrap_or_default())
            }
            Extent::While(condition) => {
                let start = self.position;
                let mut count = 0_u64;
                loop
                {
                    self.indices.push(count);
                    let goes_on = self.is_true(condition);
                    self.indices.pop();
                    if !matches!(goes_on, Ok(true))
                    {
                        self.position = start;
                        goes_on?;
                        return Ok(count);
                    }
                    count = count.saturating_add(1);
                    self.position = self.position.saturating_add(width);
                    if self.position > self.end() && !self.is_detached
                    {
                        return Err(self.fault("the array goes past the end of the file, since what it waits for never comes"));
                    }
                }
            }
        };
    }

    fn place_list(&mut self, label: Label, of: &Concrete<'t>, extent: Extent<'t>, arguments: &'t [Expression]) -> Result<(NodeId, Flow), Stop>
    {
        let is_among_bits = !matches!(of.kind, Kind::Bits(..)) && self.settle_bits(false);
        let at = self.here();
        let list = self.add_node(label, of.label, at, 0, Shape::List)?;
        self.indices.push(0);
        let placed = self.place_entries(list, of, extent, arguments);
        self.indices.pop();
        self.next_parent = None;
        self.nodes.get_mut(list).length = self.here().saturating_sub(at);
        placed?;
        if is_among_bits
        {
            self.go_on_with_bits();
        }
        return Ok((list, Flow::Next));
    }

    fn place_entries(&mut self, list: NodeId, of: &Concrete<'t>, extent: Extent<'t>, arguments: &'t [Expression]) -> Result<(), Stop>
    {
        let mut index = 0_u64;
        // An entry that says `continue` is read and left out, and the next one has its number.
        let mut kept = 0_u64;
        let mut listed = u64::MAX;
        loop
        {
            self.take_steps(1)?;
            if let Some(last) = self.indices.last_mut()
            {
                *last = index;
            }
            let goes_on = match extent
            {
                Extent::Count(count) => index < count,
                Extent::Open => !self.is_detached,
                Extent::While(condition) => self.is_true(condition)?,
            };
            if !goes_on
            {
                return Ok(());
            }
            if let Extent::Count(count) = extent
                && index == listed
            {
                return self.place_the_rest(list, of, listed, count);
            }
            let nodes = self.nodes.count();
            let at = self.here();
            self.next_parent = Some(list);
            let (node, flow) = self.place_one(Label::Index(kept), of, arguments)?;
            let is_last = matches!(extent, Extent::Open) && self.is_nothing(at, node);
            if matches!(flow, Flow::Break) || is_last
            {
                return Ok(());
            }
            if matches!(flow, Flow::Continue) && node.is_some()
            {
                self.nodes.get_mut(list).children.pop();
            }
            else
            {
                kept = kept.saturating_add(1);
            }
            if let Extent::Count(count) = extent
                && index == 0
            {
                listed = self.entries_to_list(of, count, self.nodes.count().saturating_sub(nodes))?;
            }
            index = index.saturating_add(1);
        }
    }

    /// Whether an entry is only zeros, which ends an array without a size.
    fn is_nothing(&mut self, at: u64, node: Option<NodeId>) -> bool
    {
        let length = node.map_or(0, |node| return self.nodes.get(node).length);
        let bytes = usize::try_from(length).ok().and_then(|length| return self.reader.bytes(at, length));
        return length == 0 || bytes.is_none_or(|bytes| return bytes.iter().all(|byte| return *byte == 0));
    }

    /// A pointer, and what stands where it points at.
    pub(super) fn place_pointer(
        &mut self,
        name: Option<Name>,
        address: &Concrete<'t>,
        of: &Concrete<'t>,
        extent: Option<Extent<'t>>,
        attributes: &'t [crate::syntax::Attribute],
    ) -> Result<NodeId, Stop>
    {
        let Kind::Plain(scalar @ Scalar::Whole { .. }) = address.kind else
        {
            return Err(self.fault("the type of a pointer has to be a whole number"));
        };
        let endian: Endian = address.endian.unwrap_or(self.endian);
        let at = self.take_room(scalar.length())?;
        let label = name.map_or(Label::Nothing, Label::Name);
        let given = if self.is_detached { None } else { self.reader.scalar(at, scalar, endian).and_then(|value| return value.whole()) };
        let given = given.unwrap_or_default();
        let node = self.add_node(label, of.label, at, scalar.length(), Shape::Pointer { scalar, endian, to: 0 })?;
        let moved = self.pointer_base(node, attributes, given)?;
        let target = given.saturating_add(moved).saturating_sub(i128::from(self.base));
        let to = u64::try_from(target).unwrap_or(u64::MAX);
        self.nodes.get_mut(node).shape = Shape::Pointer { scalar, endian, to };
        let target = Some(to).filter(|target| return *target < self.end());
        self.nodes.get_mut(node).shape = Shape::Pointer { scalar, endian, to: target.unwrap_or(u64::MAX) };
        let Some(target) = target.filter(|_| return !self.is_detached) else
        {
            if !self.is_detached
            {
                self.warn_once("some pointers point outside of the file, so nothing is shown behind them");
            }
            return Ok(node);
        };
        let behind = std::mem::replace(&mut self.position, target);
        let around = self.bits.take();
        self.next_parent = Some(node);
        // What is pointed at may point on, so this counts as going deeper.
        self.enter()?;
        let placed = match extent
        {
            Some(extent) => self.place_array(Label::Target(name), of, extent, &[]),
            None => self.place_one(Label::Target(name), of, &[]),
        };
        self.leave();
        self.next_parent = None;
        self.position = behind;
        self.bits = around;
        placed?;
        return Ok(node);
    }
}

/// `given` in a list that may have room for more.
pub(super) fn laid_over(empty: Value, given: &[Value]) -> Value
{
    return match empty
    {
        Value::Text(text) => {
            let mut bytes: Vec<u8> = given.iter().map(|value| return value.whole().and_then(|number| return u8::try_from(number & 0xFF).ok()).unwrap_or_default()).collect();
            bytes.extend(text.iter().skip(given.len()));
            Value::Text(Rc::new(bytes))
        }
        Value::Row(row) => Value::Row(Rc::new(given.iter().chain(row.iter().skip(given.len())).cloned().collect())),
        other => other,
    };
}
