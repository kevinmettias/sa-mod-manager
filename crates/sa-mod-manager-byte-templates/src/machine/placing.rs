//! Putting one value of a type where the template is in the file.

use super::frames::{Frame, FrameKind};
use super::nodes::{Label, Node, NodeId, Shape};
use super::types::{Arguments, Concrete, Kind};
use super::values::Value;
use super::{Flow, Machine, Stop};
use crate::names::Name;
use crate::syntax::{AttributeKind, Expression, Group, Scalar, TypeDeclaration, TypeId, TypeKind};
use sa_mod_manager_byte_editing::values::{Endian, TextKind};

/// Looked through at once for the end of a text.
const TEXT_WINDOW: usize = 256;

impl<'t> Machine<'t>
{
    /// Places one value of a type and goes on behind it. What takes room without being
    /// anything has no node.
    pub(super) fn place_one(&mut self, label: Label, concrete: &Concrete<'t>, arguments: &'t [Expression]) -> Result<(Option<NodeId>, Flow), Stop>
    {
        let is_among_bits = self.settle_bits(matches!(concrete.kind, Kind::Bits(..)));
        let order = self.endian;
        let endian = concrete.endian.unwrap_or(order);
        let mut flow = Flow::Next;
        let node = match &concrete.kind
        {
            Kind::Plain(scalar) => Some(self.place_plain(label, concrete.label, *scalar, endian)?),
            Kind::Ended(kind) => Some(self.place_ended(label, concrete.label, *kind, endian)?),
            Kind::Entry(id) => Some(self.place_entry(label, concrete, *id)?),
            Kind::Group(id, given) => {
                self.endian = endian;
                let placed = self.place_group(label, *id, given, arguments);
                if concrete.endian.is_some()
                {
                    self.endian = order;
                }
                let (node, after) = placed?;
                flow = after;
                Some(node)
            }
            Kind::Bits(id, given) => {
                self.endian = endian;
                let placed = self.place_bit_group(label, *id, given);
                if concrete.endian.is_some()
                {
                    self.endian = order;
                }
                let (node, after) = placed?;
                flow = after;
                Some(node)
            }
            Kind::Row(of, extent) => {
                let (node, after) = self.place_many(label, of, *extent)?;
                flow = after;
                node
            }
            Kind::Library(library, given) => crate::natives::place_library_type(self, label, concrete.label, *library, given, endian)?,
            Kind::Padding => {
                self.next_parent = None;
                self.position = self.position.saturating_add(1);
                None
            }
            Kind::Str | Kind::Auto | Kind::Nothing => {
                let name = self.program.names.text(concrete.label);
                return Err(self.fault(format!("a `{name}` has no size of its own, so none can be in the file")));
            }
        };
        if let Some(node) = node
        {
            for attributes in &concrete.attributes
            {
                self.dress(node, attributes)?;
            }
        }
        if is_among_bits
        {
            self.go_on_with_bits();
        }
        return Ok((node, flow));
    }

    /// Adds a field to what is being read, whether or not it is in the file.
    pub(crate) fn add_node(&mut self, label: Label, type_name: Name, at: u64, length: u64, shape: Shape) -> Result<NodeId, Stop>
    {
        let parent = self.next_parent.take().unwrap_or_else(|| return self.owner());
        let node = Node { label, type_name, at, length, shape, parent, is_detached: self.is_detached, children: Vec::new(), color: self.color, extra: None };
        let Some(id) = self.nodes.add(node) else
        {
            return Err(self.limit(format!("the template finds more than {} fields", self.options.most_fields)));
        };
        if self.nodes.get(parent).is_detached == self.is_detached
        {
            self.nodes.attach(parent, id);
        }
        return Ok(id);
    }

    /// Goes past `length` bytes, which have to be there.
    pub(crate) fn take_room(&mut self, length: u64) -> Result<u64, Stop>
    {
        let at = self.position;
        if !self.is_detached && !self.reader.is_there(at, length)
        {
            let place = self.address(at);
            return Err(self.fault(format!("{} wanted at {place:#X}, but nothing can be read there; the file has {}", are_bytes(length), bytes_of(self.end()))));
        }
        self.position = at.saturating_add(length);
        return Ok(at);
    }

    /// Whether what is placed now is only in the template.
    pub(crate) fn is_detached(&self) -> bool
    {
        return self.is_detached;
    }

    pub(crate) fn place_plain(&mut self, label: Label, type_name: Name, scalar: Scalar, endian: Endian) -> Result<NodeId, Stop>
    {
        let at = self.take_room(scalar.length())?;
        let node = self.add_node(label, type_name, at, scalar.length(), Shape::Plain(scalar, endian))?;
        if self.is_detached
        {
            self.nodes.extra(node).value = Some(nothing_of(scalar));
        }
        return Ok(node);
    }

    /// A text up to its zero, which belongs to it.
    fn place_ended(&mut self, label: Label, type_name: Name, kind: TextKind, endian: Endian) -> Result<NodeId, Stop>
    {
        let bytes = if kind == TextKind::Utf8 { 1 } else { 2 };
        let length = if self.is_detached { u64::from(bytes) } else { self.length_to_zero(self.position, bytes)? };
        let at = self.take_room(length)?;
        let kind = if bytes == 1 { kind } else { crate::syntax::text_kind(bytes, endian) };
        let shape = Shape::Text { kind, bytes, is_ended: true };
        let node = self.add_node(label, type_name, at, length, shape)?;
        if self.is_detached
        {
            self.nodes.extra(node).value = Some(Value::text(""));
        }
        return Ok(node);
    }

    /// How many bytes a text of characters of `width` bytes takes from `at` on, with its zero.
    pub(crate) fn length_to_zero(&mut self, at: u64, width: u8) -> Result<u64, Stop>
    {
        let width = usize::from(width).max(1);
        let mut length = 0_u64;
        loop
        {
            let place = at.saturating_add(length);
            let left = usize::try_from(self.end().saturating_sub(place)).unwrap_or(usize::MAX);
            let window = self.reader.bytes(place, left.min(TEXT_WINDOW)).unwrap_or_default();
            self.pay_for_reading(u64::try_from(window.len()).unwrap_or(u64::MAX))?;
            let units = window.chunks_exact(width);
            if units.len() == 0
            {
                return Err(self.fault(format!("the text at {:#X} never ends", self.address(at))));
            }
            let whole = units.len();
            if let Some(index) = units.clone().position(|unit| return unit.iter().all(|byte| return *byte == 0))
            {
                let read = index.saturating_add(1).saturating_mul(width);
                return Ok(length.saturating_add(u64::try_from(read).unwrap_or(u64::MAX)));
            }
            length = length.saturating_add(u64::try_from(whole.saturating_mul(width)).unwrap_or(u64::MAX));
        }
    }

    fn place_entry(&mut self, label: Label, concrete: &Concrete<'t>, id: TypeId) -> Result<NodeId, Stop>
    {
        let table = self.enumeration(id)?;
        let endian = concrete.endian.or(table.endian).unwrap_or(self.endian);
        let at = self.take_room(table.scalar.length())?;
        let node = self.add_node(label, concrete.label, at, table.scalar.length(), Shape::Entry { id, scalar: table.scalar, endian })?;
        if self.is_detached
        {
            self.nodes.extra(node).value = Some(Value::Entry(id.0, 0));
        }
        self.dress_as_type(node, id)?;
        return Ok(node);
    }

    fn dress_as_type(&mut self, node: NodeId, id: TypeId) -> Result<(), Stop>
    {
        let Some(declaration) = self.declaration(id).filter(|declaration| return !declaration.attributes.is_empty()) else
        {
            return Ok(());
        };
        return self.dress(node, &declaration.attributes);
    }

    /// A structure or a union with everything in it.
    fn place_group(&mut self, label: Label, id: TypeId, given: &Arguments<'t>, arguments: &'t [Expression]) -> Result<(NodeId, Flow), Stop>
    {
        let Some(declaration) = self.declaration(id) else
        {
            return Err(self.fault("there is no such type"));
        };
        let TypeKind::Group(group) = &declaration.kind else
        {
            return Err(self.fault("this is no structure"));
        };
        let handed = self.hand_over(&group.takes, arguments)?;
        self.enter()?;
        let at = self.position;
        let node = self.add_node(label, declaration.name, at, 0, Shape::Group)?;
        let mut frame = Frame::new(FrameKind::Group, node);
        frame.union = group.is_union.then_some((at, at));
        self.frames.push(frame);
        self.receive(&group.takes, handed)?;
        let read = self.read_group(declaration, group, given);
        let union = self.frame().and_then(|frame| return frame.union);
        if let Some((_, furthest)) = union
        {
            self.position = furthest;
        }
        let read = read.and_then(|flow| {
            self.fix_size(at, node, &declaration.attributes)?;
            self.nodes.get_mut(node).length = self.length_of_group(node, at);
            // The members are in sight while the attributes are worked out.
            self.dress_inside(node, &declaration.attributes)?;
            return Ok(flow);
        });
        self.nodes.get_mut(node).length = self.length_of_group(node, at);
        self.close(node);
        self.leave();
        return read.map(|flow| return (node, flow));
    }

    /// Ends the frame of a structure and keeps the variables it had.
    pub(super) fn close(&mut self, node: NodeId)
    {
        let variables = self.frames.pop().map_or_else(Vec::new, Frame::into_variables);
        if !variables.is_empty()
        {
            self.nodes.extra(node).variables = variables;
        }
    }

    fn read_group(&mut self, declaration: &'t TypeDeclaration, group: &'t Group, given: &Arguments<'t>) -> Result<Flow, Stop>
    {
        self.bind_top(declaration, given)?;
        for parent in &group.parents
        {
            let concrete = self.resolve(parent)?;
            let Kind::Group(id, given) = &concrete.kind else
            {
                return Err(self.fault(format!("`{}` is no structure, so nothing can come from it", self.program.names.text(concrete.label))));
            };
            let Some(declaration) = self.declaration(*id) else
            {
                continue;
            };
            if let TypeKind::Group(group) = &declaration.kind
            {
                self.enter()?;
                let flow = self.read_group(declaration, group, given);
                self.leave();
                if !matches!(flow, Ok(Flow::Next))
                {
                    return flow;
                }
            }
        }
        let flow = self.run_all(&group.body)?;
        // `return` ends the structure, and the other two mean the array it is in.
        return Ok(if matches!(flow, Flow::Return(_)) { Flow::Next } else { flow });
    }

    /// Tells the innermost frame what the parameters of its type are.
    pub(super) fn bind_top(&mut self, declaration: &'t TypeDeclaration, given: &Arguments<'t>) -> Result<(), Stop>
    {
        if declaration.parameters.is_empty()
        {
            return Ok(());
        }
        let Some(mut frame) = self.frames.pop() else
        {
            return Ok(());
        };
        let bound = self.bind(&mut frame, &declaration.parameters, given.as_deref().map_or(&[][..], Vec::as_slice));
        self.frames.push(frame);
        return bound;
    }

    /// `fixed_size`: the thing takes as many bytes as is said, whatever is in it.
    pub(super) fn fix_size(&mut self, at: u64, node: NodeId, attributes: &'t [crate::syntax::Attribute]) -> Result<(), Stop>
    {
        let Some(attribute) = attributes.iter().find(|attribute| return attribute.kind == AttributeKind::Size) else
        {
            return Ok(());
        };
        let size = self.attribute_value(node, attribute)?;
        if let Some(size) = size.and_then(|size| return size.whole()).and_then(|size| return u64::try_from(size).ok())
        {
            let taken = self.position.saturating_sub(at);
            if taken > size && !self.is_template()
            {
                return Err(self.fault(format!("this is fixed to {}, but what is in it takes {}", bytes_of(size), bytes_of(taken))));
            }
            self.position = at.saturating_add(size);
        }
        return Ok(());
    }

    /// From where a structure began to where the template is now. One that jumped back
    /// reaches as far as its members do.
    fn length_of_group(&self, node: NodeId, at: u64) -> u64
    {
        let reached = self.position.saturating_sub(at);
        if self.position >= at && !self.is_template()
        {
            return reached;
        }
        let ends = self.nodes.get(node).children.iter().map(|child| {
            let child = self.nodes.get(*child);
            return if child.at >= at { child.at.saturating_add(child.length).saturating_sub(at) } else { 0 };
        });
        let furthest = ends.max().unwrap_or_default();
        return if furthest == 0 { reached } else { furthest };
    }
}

/// What a variable of this type holds before it is given anything.
pub(super) fn nothing_of(scalar: Scalar) -> Value
{
    return match scalar
    {
        Scalar::Whole { .. } => Value::Whole(0),
        Scalar::Real { .. } => Value::Real(0.0),
        Scalar::Flag => Value::Flag(false),
        Scalar::Character { .. } => Value::Character(0),
    };
}

fn bytes_of(count: u64) -> String
{
    return if count == 1 { "1 byte".to_string() } else { format!("{count} bytes") };
}

fn are_bytes(count: u64) -> String
{
    return format!("{} {}", bytes_of(count), if count == 1 { "is" } else { "are" });
}
