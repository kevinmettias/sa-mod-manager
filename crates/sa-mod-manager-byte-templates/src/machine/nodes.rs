//! The fields that were placed so far. They speak of each other by number, since a
//! template goes back and forth between them while they are still being made.

use super::values::Value;
use crate::names::Name;
use crate::syntax::{Attribute, Scalar, TypeId};
use sa_mod_manager_byte_editing::values::{Endian, TextKind};
use std::collections::HashMap;
use std::rc::Rc;

/// From this many children on they are looked up instead of gone through.
const MANY_CHILDREN: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NodeId(u32);

impl NodeId
{
    fn index(self) -> usize
    {
        return usize::try_from(self.0).unwrap_or(usize::MAX);
    }
}

/// How a field is called among its siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Label
{
    Name(Name),
    Index(u64),
    /// What a pointer with this name points at.
    Target(Option<Name>),
    Nothing,
}

#[derive(Clone, Debug)]
pub(crate) enum Shape
{
    Group,
    /// An array whose entries are fields of their own.
    List,
    Plain(Scalar, Endian),
    /// A row of characters, of this many bytes each.
    Text { kind: TextKind, bytes: u8, is_ended: bool },
    /// An array of plain values.
    Row { scalar: Scalar, endian: Endian, count: u64 },
    Entry { id: TypeId, scalar: Scalar, endian: Endian },
    Bits(BitField),
    Pointer { scalar: Scalar, endian: Endian, to: u64 },
    /// Bytes of which only their maker knows what they say.
    Bytes,
}

/// Some bits of the number that stands at `unit_at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BitField
{
    /// The number, or nothing when it is one of a width that there is no kind for.
    pub unit: Option<Scalar>,
    pub endian: Endian,
    pub from: u32,
    pub count: u32,
    pub value: u128,
    pub scalar: Scalar,
    pub entry: Option<TypeId>,
}

#[derive(Debug)]
pub(crate) struct Node<'t>
{
    pub label: Label,
    pub type_name: Name,
    pub at: u64,
    pub length: u64,
    pub shape: Shape,
    pub parent: NodeId,
    /// Whether it is only in the template and not in the file.
    pub is_detached: bool,
    /// Which bytes it is in: those of the file, or of a section of the template.
    pub section: usize,
    pub children: Vec<NodeId>,
    pub color: Option<[u8; 3]>,
    pub extra: Option<Box<Extra<'t>>>,
}

/// What few fields have.
#[derive(Debug, Default)]
pub(crate) struct Extra<'t>
{
    /// Its value, when it is not what its bytes say.
    pub value: Option<Value>,
    pub shown: Option<Rc<str>>,
    /// Whether that is what the function said that the template has for it.
    pub is_asked: bool,
    pub name: Option<Rc<str>>,
    pub comment: Option<Rc<str>>,
    pub is_hidden: bool,
    pub is_inline: bool,
    /// The variables that a structure had when it was done.
    pub variables: Vec<(Name, Value)>,
    pub attributes: Vec<&'t [Attribute]>,
    /// Those of them that an array has from the type of its entries.
    pub attributes_of_entries: Option<&'t [Attribute]>,
    /// The children by their names, when there are many.
    children: Option<HashMap<Name, Vec<NodeId>>>,
}

pub(crate) struct Nodes<'t>
{
    all: Vec<Node<'t>>,
    most: usize,
    /// Given out when somebody asks for a node that is not there.
    nobody: Node<'t>,
}

impl<'t> Nodes<'t>
{
    /// The one that everything else is in.
    pub const ROOT: NodeId = NodeId(0);

    pub fn new(most: usize) -> Self
    {
        let root = || {
            return Node {
                label: Label::Nothing,
                type_name: Name::default(),
                at: 0,
                length: 0,
                shape: Shape::Group,
                parent: Self::ROOT,
                is_detached: false,
                section: 0,
                children: Vec::new(),
                color: None,
                extra: None,
            };
        };
        return Self { all: vec![root()], most, nobody: root() };
    }

    /// How many more there may be.
    pub fn room(&self) -> usize
    {
        return self.most.saturating_add(1).saturating_sub(self.all.len());
    }

    pub fn count(&self) -> usize
    {
        return self.all.len();
    }

    /// `None` when there are as many as there may be.
    pub fn add(&mut self, node: Node<'t>) -> Option<NodeId>
    {
        if self.all.len() > self.most
        {
            return None;
        }
        let id = NodeId(u32::try_from(self.all.len()).ok()?);
        self.all.push(node);
        return Some(id);
    }

    /// Forgets the nodes from the one numbered `count` on, which nobody speaks of.
    pub fn forget_from(&mut self, count: usize)
    {
        self.all.truncate(count);
    }

    pub fn get(&self, id: NodeId) -> &Node<'t>
    {
        return self.all.get(id.index()).unwrap_or(&self.nobody);
    }

    pub fn get_mut(&mut self, id: NodeId) -> &mut Node<'t>
    {
        return self.all.get_mut(id.index()).unwrap_or(&mut self.nobody);
    }

    pub fn extra(&mut self, id: NodeId) -> &mut Extra<'t>
    {
        return self.get_mut(id).extra.get_or_insert_default();
    }

    /// Hangs a node into the one it belongs to.
    pub fn attach(&mut self, parent: NodeId, child: NodeId)
    {
        let label = self.get(child).label;
        let count = self.get(parent).children.len();
        if count == MANY_CHILDREN && matches!(self.get(parent).shape, Shape::Group)
        {
            let mut named: HashMap<Name, Vec<NodeId>> = HashMap::new();
            for own in &self.get(parent).children
            {
                if let Label::Name(name) = self.get(*own).label
                {
                    named.entry(name).or_default().push(*own);
                }
            }
            self.extra(parent).children = Some(named);
        }
        let node = self.get_mut(parent);
        node.children.push(child);
        let named = node.extra.as_mut().and_then(|extra| return extra.children.as_mut());
        if let (Some(named), Label::Name(name)) = (named, label)
        {
            named.entry(name).or_default().push(child);
        }
    }

    /// Takes away the children of a field from the one numbered `count` on.
    pub fn drop_children_from(&mut self, parent: NodeId, count: usize)
    {
        let node = self.get_mut(parent);
        let dropped = node.children.split_off(count.min(node.children.len()));
        if let Some(named) = node.extra.as_mut().and_then(|extra| return extra.children.as_mut())
        {
            for own in named.values_mut()
            {
                own.retain(|child| return !dropped.contains(child));
            }
        }
    }

    /// How many entries or members a field has.
    pub fn entries_of(&self, id: NodeId) -> u64
    {
        let node = self.get(id);
        return match node.shape
        {
            Shape::Row { count, .. } => count,
            Shape::Text { bytes, .. } => node.length.checked_div(u64::from(bytes)).unwrap_or_default(),
            _ => u64::try_from(node.children.len()).unwrap_or(u64::MAX),
        };
    }

    /// The child that got this name last, which is the one that is meant when there are several.
    pub fn child(&self, parent: NodeId, name: Name) -> Option<NodeId>
    {
        let node = self.get(parent);
        if let Some(named) = node.extra.as_ref().and_then(|extra| return extra.children.as_ref())
        {
            return named.get(&name).and_then(|own| return own.last()).copied();
        }
        return node.children.iter().rev().find(|child| return self.get(**child).label == Label::Name(name)).copied();
    }

    /// The child that is number `index` of those with this name, and how many there are.
    pub fn child_among(&self, parent: NodeId, name: Name, index: usize) -> (Option<NodeId>, usize)
    {
        let node = self.get(parent);
        if let Some(named) = node.extra.as_ref().and_then(|extra| return extra.children.as_ref())
        {
            let own = named.get(&name).map_or(&[][..], Vec::as_slice);
            return (own.get(index).copied(), own.len());
        }
        let own = || return node.children.iter().filter(|child| return self.get(**child).label == Label::Name(name));
        return (own().nth(index).copied(), own().count());
    }
}
