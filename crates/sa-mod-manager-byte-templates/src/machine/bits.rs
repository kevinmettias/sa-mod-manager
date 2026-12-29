//! Fields of a few bits. A bitfield of `ImHex` is a stretch of bits of its own; in a
//! template of the 010 Editor such fields share a number of the type they are given.

use super::nodes::{BitField, Label, NodeId, Shape};
use super::types::{Arguments, Concrete, Kind};
use super::values::Value;
use super::{Flow, Frame, FrameKind, Machine, Stop};
use crate::names::Name;
use crate::syntax::{Attribute, AttributeKind, Scalar, TypeId, TypeKind};
use sa_mod_manager_byte_editing::values::Endian;

/// Where the next bits are.
#[derive(Clone, Copy, Debug)]
pub(super) struct BitCursor
{
    /// Where the first of them is.
    start: u64,
    used: u64,
    /// How many bits there are, when the first field gets the last of them.
    reversed: Option<u64>,
    /// The number that fields of a template share.
    unit: Option<Scalar>,
}

/// What a field of bits is, but for where it stands.
struct Wanted
{
    label: Label,
    type_name: Name,
    scalar: Scalar,
    entry: Option<TypeId>,
    count: u32,
}

fn mask(count: u32) -> u128
{
    return u128::MAX.checked_shr(128_u32.saturating_sub(count)).unwrap_or_default();
}

impl BitField
{
    /// The bits as what the template says they are.
    pub fn meaning(&self) -> Value
    {
        let whole = match self.scalar
        {
            Scalar::Whole { is_signed: true, .. } => {
                let spare = 128_u32.saturating_sub(self.count);
                self.value.checked_shl(spare).unwrap_or_default().cast_signed().checked_shr(spare).unwrap_or_default()
            }
            _ => self.value.cast_signed(),
        };
        return match (self.entry, self.scalar)
        {
            (Some(id), _) => Value::Entry(id.0, whole),
            (None, Scalar::Flag) => Value::Flag(whole != 0),
            _ => Value::Whole(whole),
        };
    }
}

impl<'t> Machine<'t>
{
    /// Says that something else than bits comes next. Gives back whether bits may follow it.
    pub(super) fn settle_bits(&mut self, is_bit_group: bool) -> bool
    {
        let Some(cursor) = self.bits.filter(|_| return !is_bit_group) else
        {
            return false;
        };
        self.bits = None;
        if cursor.unit.is_some()
        {
            return false;
        }
        self.position = cursor.start.saturating_add(cursor.used.div_ceil(8));
        return true;
    }

    /// Bits go on where the last thing between them ended.
    pub(super) fn go_on_with_bits(&mut self)
    {
        self.bits = Some(BitCursor { start: self.position, used: 0, reversed: None, unit: None });
    }

    /// How many bits of the byte at the place of now were taken already.
    pub(crate) fn bit_offset(&self) -> u64
    {
        return self.bits.map_or(0, |cursor| return cursor.used % 8);
    }

    /// Where the template is, which is in the middle of a bitfield while one is read.
    pub(crate) fn here(&self) -> u64
    {
        return match self.bits
        {
            Some(BitCursor { start, used, unit: None, .. }) => start.saturating_add(used / 8),
            _ => self.position,
        };
    }

    /// A whole bitfield of `ImHex`. One in another goes on in the middle of a byte.
    pub(super) fn place_bit_group(&mut self, label: Label, id: TypeId, given: &Arguments<'t>) -> Result<(NodeId, Flow), Stop>
    {
        let Some((declaration, TypeKind::Bits(body))) = self.declaration(id).map(|declaration| return (declaration, &declaration.kind)) else
        {
            return Err(self.fault("this is no bitfield"));
        };
        self.enter()?;
        let at = self.here();
        let node = self.add_node(label, declaration.name, at, 0, Shape::Group)?;
        self.frames.push(Frame::new(FrameKind::Group, node));
        let around = self.bits;
        self.bind_top(declaration, given)?;
        let reversed = self.bits_in_reverse(&declaration.attributes)?;
        if around.is_none() || reversed.is_some()
        {
            self.bits = Some(BitCursor { start: at, used: 0, reversed, unit: None });
        }
        let read = self.run_all(body);
        let (start, used) = self.bits.map_or((self.position, 0), |cursor| return (cursor.start, cursor.used.max(cursor.reversed.unwrap_or_default())));
        let end = start.saturating_add(used.div_ceil(8));
        if around.is_none()
        {
            self.bits = None;
            self.position = end;
            if read.is_ok()
            {
                self.fix_size(at, node, &declaration.attributes)?;
            }
        }
        let end = if around.is_none() { self.position } else { end };
        self.nodes.get_mut(node).length = end.saturating_sub(at);
        let dressed = if read.is_ok() { self.dress_inside(node, &declaration.attributes) } else { Ok(()) };
        self.close(node);
        self.leave();
        let flow = read?;
        dressed?;
        return Ok((node, if matches!(flow, Flow::Return(_)) { Flow::Next } else { flow }));
    }

    /// `bitfield_order(MostToLeastSignificant, 16)`: how many bits there are, when the
    /// fields begin at the other end than the order of the bytes says.
    fn bits_in_reverse(&mut self, attributes: &'t [Attribute]) -> Result<Option<u64>, Stop>
    {
        let Some(attribute) = attributes.iter().find(|attribute| return attribute.kind == AttributeKind::BitOrder) else
        {
            return Ok(None);
        };
        let [order, size] = attribute.arguments.as_slice() else
        {
            return Err(self.fault("`bitfield_order` takes an order and how many bits there are"));
        };
        let begins_at_most = self.whole(order)? == 0;
        let size = self.whole(size)?;
        let size = u64::try_from(size).ok().filter(|size| return *size <= 1 << 20);
        let size = size.ok_or_else(|| return self.fault("a bitfield cannot have that many bits"))?;
        return Ok((begins_at_most == (self.endian == Endian::Little)).then_some(size));
    }

    /// Places `count` bits. Without a name they are only passed.
    pub(super) fn place_bits(&mut self, name: Option<Name>, concrete: &Concrete<'t>, count: i128) -> Result<Option<NodeId>, Stop>
    {
        let count = u32::try_from(count).ok().filter(|count| return *count <= 128);
        let Some(count) = count else
        {
            return Err(self.fault("a field can have from 0 to 128 bits"));
        };
        let (scalar, entry) = match &concrete.kind
        {
            Kind::Plain(scalar) => (*scalar, None),
            Kind::Entry(id) => (self.enumeration(*id)?.scalar, Some(*id)),
            _ => return Err(self.fault("only numbers, `bool` and enumerations can have a few bits")),
        };
        let label = name.map_or(Label::Nothing, Label::Name);
        let wanted = Wanted { label, type_name: concrete.label, scalar, entry, count };
        if self.is_template()
        {
            return self.place_bits_of_number(&wanted, name.is_some());
        }
        return self.place_bits_of_stretch(&wanted, name.is_some());
    }

    fn place_bits_of_stretch(&mut self, wanted: &Wanted, is_shown: bool) -> Result<Option<NodeId>, Stop>
    {
        let mut cursor = self.bits.unwrap_or(BitCursor { start: self.position, used: 0, reversed: None, unit: None });
        let count = u64::from(wanted.count);
        let offset = match cursor.reversed
        {
            Some(size) => size.saturating_sub(cursor.used).saturating_sub(count),
            None => cursor.used,
        };
        cursor.used = cursor.used.saturating_add(count);
        let start = cursor.start;
        self.bits = Some(cursor);
        if !is_shown || count == 0
        {
            return Ok(None);
        }
        let first = start.saturating_add(offset / 8);
        let shift = offset % 8;
        let span = shift.saturating_add(count).div_ceil(8);
        let (at, bytes, unit) = self.unit_around(first, span);
        let before = first.saturating_sub(at).saturating_mul(8).saturating_add(shift);
        let endian = self.endian;
        let from = match endian
        {
            Endian::Little => before,
            Endian::Big => bytes.saturating_mul(8).saturating_sub(before).saturating_sub(count),
        };
        return self.add_bits(wanted, at, bytes, unit, u32::try_from(from).unwrap_or_default()).map(Some);
    }

    /// A number that has all of the `span` bytes from `first` on, and that there is a kind for.
    fn unit_around(&self, first: u64, span: u64) -> (u64, u64, Option<Scalar>)
    {
        let known = |bytes: u64| return u8::try_from(bytes).ok().map(Scalar::unsigned);
        if matches!(span, 1..=4 | 8)
        {
            return (first, span, known(span));
        }
        if span < 8
        {
            if first.saturating_add(8) <= self.end() || self.is_detached
            {
                return (first, 8, known(8));
            }
            if let Some(at) = first.saturating_add(span).checked_sub(8)
            {
                return (at, 8, known(8));
            }
        }
        return (first, span, None);
    }

    fn add_bits(&mut self, wanted: &Wanted, at: u64, bytes: u64, unit: Option<Scalar>, from: u32) -> Result<NodeId, Stop>
    {
        let mut value = 0;
        let endian = self.endian;
        if !self.is_detached
        {
            let Some(raw) = usize::try_from(bytes).ok().filter(|bytes| return *bytes <= 17).and_then(|bytes| return self.reader.bytes(at, bytes)) else
            {
                return Err(self.fault(format!("{} bits are wanted at {:#X}, but nothing can be read there", wanted.count, self.address(at))));
            };
            value = taken(&raw, endian, from) & mask(wanted.count);
        }
        let field = BitField { unit, endian, from, count: wanted.count, value, scalar: wanted.scalar, entry: wanted.entry };
        let node = self.add_node(wanted.label, wanted.type_name, at, bytes, Shape::Bits(field))?;
        if self.is_detached
        {
            self.nodes.extra(node).value = Some(field.meaning());
        }
        return Ok(node);
    }

    /// Fields of a template share a number until it is full or one of another width comes.
    fn place_bits_of_number(&mut self, wanted: &Wanted, is_shown: bool) -> Result<Option<NodeId>, Stop>
    {
        let bytes = wanted.scalar.length();
        let size = bytes.saturating_mul(8);
        let count = u64::from(wanted.count);
        if count > size
        {
            return Err(self.fault(format!("{count} bits are more than the {size} of the type")));
        }
        if count == 0
        {
            self.bits = None;
            return Ok(None);
        }
        let begins_low = self.bit_order.is_right_to_left.unwrap_or(self.endian == Endian::Little);
        let shared = self.bits.filter(|cursor| {
            let is_same = cursor.unit.is_some_and(|unit| return unit.length() == bytes) && cursor.start.saturating_add(bytes) == self.position;
            return is_same && cursor.used.saturating_add(count) <= size;
        });
        let mut cursor = match shared
        {
            Some(cursor) => cursor,
            None if !self.bit_order.is_padded => return self.place_packed_bits(wanted, is_shown, begins_low),
            None => BitCursor { start: self.take_room(bytes)?, used: 0, reversed: None, unit: Some(wanted.scalar) },
        };
        let from = if begins_low { cursor.used } else { size.saturating_sub(cursor.used).saturating_sub(count) };
        cursor.used = cursor.used.saturating_add(count);
        self.bits = Some(cursor);
        if !is_shown
        {
            return Ok(None);
        }
        let unit = Some(match wanted.scalar
        {
            Scalar::Flag => Scalar::unsigned(1),
            scalar => scalar,
        });
        return self.add_bits(wanted, cursor.start, bytes, unit, u32::try_from(from).unwrap_or_default()).map(Some);
    }

    /// Without padding the bits follow each other whatever their types are.
    fn place_packed_bits(&mut self, wanted: &Wanted, is_shown: bool, begins_low: bool) -> Result<Option<NodeId>, Stop>
    {
        let cursor = self.bits.filter(|cursor| return cursor.unit.is_none() && cursor.start.saturating_add(cursor.used.div_ceil(8)) == self.position);
        self.bits = Some(cursor.unwrap_or(BitCursor { start: self.position, used: 0, reversed: None, unit: None }));
        let order = std::mem::replace(&mut self.endian, if begins_low { Endian::Little } else { Endian::Big });
        let placed = self.place_bits_of_stretch(wanted, is_shown);
        self.endian = order;
        if let Some(cursor) = self.bits
        {
            self.position = cursor.start.saturating_add(cursor.used.div_ceil(8));
        }
        return placed;
    }
}

/// The number that `bytes` are, without the lowest `from` bits.
fn taken(bytes: &[u8], endian: Endian, from: u32) -> u128
{
    let ordered: Box<dyn Iterator<Item = &u8>> = match endian
    {
        Endian::Little => Box::new(bytes.iter()),
        Endian::Big => Box::new(bytes.iter().rev()),
    };
    let mut value = 0_u128;
    for (index, byte) in ordered.enumerate()
    {
        let place = i64::try_from(index).unwrap_or_default().saturating_mul(8).saturating_sub(i64::from(from));
        let byte = u128::from(*byte);
        let distance = u32::try_from(place.unsigned_abs()).unwrap_or(u32::MAX);
        value |= if place >= 0 { byte.checked_shl(distance) } else { byte.checked_shr(distance) }.unwrap_or_default();
    }
    return value;
}
