//! What a type is where it is used: other names are followed, and parameters are filled in.

use super::frames::{Frame, FrameKind};
use super::nodes::{NodeId, Nodes};
use super::values::Value;
use super::{Machine, Stop};
use crate::names::Name;
use crate::natives::LibraryType;
use crate::syntax::{ArraySize, Attribute, Expression, MOST_NAMES, Scalar, TypeArgument, TypeBase, TypeDeclaration, TypeId, TypeKind, TypeUse};
use sa_mod_manager_byte_editing::values::{Endian, TextKind};
use std::rc::Rc;

/// What a parameter of a type is given.
#[derive(Clone, Debug)]
pub(crate) enum Argument<'t>
{
    Type(Concrete<'t>),
    Value(Value),
}

pub(crate) type Arguments<'t> = Option<Rc<Vec<Argument<'t>>>>;

#[derive(Clone, Debug)]
pub(crate) struct Concrete<'t>
{
    pub kind: Kind<'t>,
    pub endian: Option<Endian>,
    pub label: Name,
    /// The attributes of the names it went by, which count for whatever is of the type.
    pub attributes: Vec<&'t [Attribute]>,
}

#[derive(Clone, Debug)]
pub(crate) enum Kind<'t>
{
    Plain(Scalar),
    /// Goes on until there is a zero.
    Ended(TextKind),
    Str,
    Auto,
    Nothing,
    Padding,
    Group(TypeId, Arguments<'t>),
    Bits(TypeId, Arguments<'t>),
    Entry(TypeId),
    Library(LibraryType, Arguments<'t>),
    /// A type that is an array already.
    Row(Rc<Concrete<'t>>, Extent<'t>),
}

/// How many entries an array has.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Extent<'t>
{
    Count(u64),
    /// Until there is one of nothing but zeros.
    Open,
    While(&'t Expression),
}

impl<'t> Machine<'t>
{
    pub(super) fn declaration(&self, id: TypeId) -> Option<&'t TypeDeclaration>
    {
        return usize::try_from(id.0).ok().and_then(|index| return self.program.types.get(index));
    }

    /// What `type_use` is here and now.
    pub(super) fn resolve(&mut self, type_use: &'t TypeUse) -> Result<Concrete<'t>, Stop>
    {
        return self.resolve_nested(type_use, 0);
    }

    fn resolve_nested(&mut self, type_use: &'t TypeUse, depth: usize) -> Result<Concrete<'t>, Stop>
    {
        self.place = type_use.place;
        if depth > MOST_NAMES
        {
            return Err(self.fault(format!("`{}` stands for itself", self.program.names.text(type_use.label))));
        }
        let made = |kind: Kind<'t>| return Concrete { kind, endian: type_use.endian, label: type_use.label, attributes: Vec::new() };
        let id = match type_use.base
        {
            TypeBase::Plain(scalar) => return Ok(made(Kind::Plain(scalar))),
            TypeBase::Ended(text) => return Ok(made(Kind::Ended(text))),
            TypeBase::Str => return Ok(made(Kind::Str)),
            TypeBase::Auto => return Ok(made(Kind::Auto)),
            TypeBase::Nothing => return Ok(made(Kind::Nothing)),
            TypeBase::Padding => return Ok(made(Kind::Padding)),
            TypeBase::Library(library) => {
                let arguments = self.type_arguments(&type_use.arguments, depth)?;
                return Ok(made(Kind::Library(library, arguments)));
            }
            TypeBase::Parameter(name) => {
                let known = self.type_parameter(name);
                let Some(mut concrete) = known else
                {
                    return Err(self.fault(format!("`{}` was given no type", self.program.names.text(name))));
                };
                concrete.endian = type_use.endian.or(concrete.endian);
                return Ok(concrete);
            }
            TypeBase::Declared(id) => id,
            TypeBase::Late(number) => {
                let Some(id) = self.program.late_types.get(number).copied().flatten() else
                {
                    return Err(self.fault(format!("there is no type `{}`", self.program.names.text(type_use.label))));
                };
                id
            }
        };
        let Some(declaration) = self.declaration(id) else
        {
            return Err(self.fault("there is no such type"));
        };
        return match &declaration.kind
        {
            TypeKind::Announced => Err(self.fault(format!("`{}` is announced, but nothing says what is in it", self.program.names.text(declaration.name)))),
            TypeKind::Group(_) => Ok(made(Kind::Group(id, self.type_arguments(&type_use.arguments, depth)?))),
            TypeKind::Bits(_) => Ok(made(Kind::Bits(id, self.type_arguments(&type_use.arguments, depth)?))),
            TypeKind::Enumeration { .. } => Ok(made(Kind::Entry(id))),
            TypeKind::Alias { to, size } => self.resolve_alias(type_use, declaration, to, size.as_ref(), depth),
        };
    }

    fn resolve_alias(
        &mut self,
        type_use: &'t TypeUse,
        declaration: &'t TypeDeclaration,
        to: &'t TypeUse,
        size: Option<&'t ArraySize>,
        depth: usize,
    ) -> Result<Concrete<'t>, Stop>
    {
        let arguments = self.type_arguments(&type_use.arguments, depth)?;
        let has_parameters = !declaration.parameters.is_empty();
        if has_parameters
        {
            let mut frame = Frame::new(FrameKind::Types, Nodes::ROOT);
            self.bind(&mut frame, &declaration.parameters, arguments.as_deref().map_or(&[][..], Vec::as_slice))?;
            self.frames.push(frame);
        }
        let aliased = self.resolve_nested(to, depth.saturating_add(1)).and_then(|concrete| {
            let Some(size) = size else
            {
                return Ok(concrete);
            };
            let extent = self.extent(size)?;
            return Ok(Concrete { endian: concrete.endian, label: concrete.label, kind: Kind::Row(Rc::new(concrete), extent), attributes: Vec::new() });
        });
        if has_parameters
        {
            self.frames.pop();
        }
        let mut concrete = aliased?;
        concrete.endian = type_use.endian.or(concrete.endian);
        concrete.label = declaration.name;
        if !declaration.attributes.is_empty()
        {
            concrete.attributes.push(&declaration.attributes);
        }
        return Ok(concrete);
    }

    fn type_arguments(&mut self, given: &'t [TypeArgument], depth: usize) -> Result<Arguments<'t>, Stop>
    {
        if given.is_empty()
        {
            return Ok(None);
        }
        let mut arguments = Vec::with_capacity(given.len());
        for argument in given
        {
            arguments.push(match argument
            {
                TypeArgument::Type(type_use) => Argument::Type(self.resolve_nested(type_use, depth.saturating_add(1))?),
                TypeArgument::Value(expression) => {
                    let value = self.evaluate(expression)?;
                    Argument::Value(self.plain(value)?)
                }
            });
        }
        return Ok(Some(Rc::new(arguments)));
    }

    pub(super) fn extent(&mut self, size: &'t ArraySize) -> Result<Extent<'t>, Stop>
    {
        return match size
        {
            ArraySize::Open => Ok(Extent::Open),
            ArraySize::While(condition) => Ok(Extent::While(condition)),
            ArraySize::Count(count) => {
                let whole = self.whole(count)?;
                let count = u64::try_from(whole).map_err(|_| return self.fault(format!("an array cannot have {whole} entries")))?;
                Ok(Extent::Count(count))
            }
        };
    }

    /// How many bytes one value of the type takes, when that is the same for all of them.
    pub(super) fn size_of_type(&mut self, concrete: &Concrete<'t>) -> Result<u64, Stop>
    {
        return match &concrete.kind
        {
            Kind::Plain(scalar) => Ok(scalar.length()),
            Kind::Entry(id) => {
                let table = self.enumeration(*id)?;
                if table.is_made { self.measure(concrete) } else { Ok(table.scalar.length()) }
            }
            Kind::Padding => Ok(1),
            Kind::Row(of, Extent::Count(count)) => Ok(self.size_of_type(of)?.saturating_mul(*count)),
            Kind::Group(id, None) => {
                if let Some(size) = self.sizes.get(&id.0)
                {
                    return Ok(*size);
                }
                let size = self.measure(concrete)?;
                self.sizes.insert(id.0, size);
                Ok(size)
            }
            Kind::Nothing | Kind::Str | Kind::Auto => Ok(0),
            _ => self.measure(concrete),
        };
    }

    /// Places one over nothing but zeros to see how much room it takes.
    fn measure(&mut self, concrete: &Concrete<'t>) -> Result<u64, Stop>
    {
        let count = self.nodes.count();
        let was_detached = std::mem::replace(&mut self.is_detached, true);
        let position = std::mem::take(&mut self.position);
        let bits = self.bits.take();
        let endian = self.endian;
        let placed = self.place_one(super::nodes::Label::Nothing, concrete, &[]);
        let size = std::mem::replace(&mut self.position, position);
        self.endian = endian;
        self.is_detached = was_detached;
        self.bits = bits;
        self.nodes.forget_from(count);
        placed?;
        return Ok(size);
    }

    /// Makes one that is only in the template.
    pub(super) fn make_detached(&mut self, concrete: &Concrete<'t>, arguments: &'t [Expression]) -> Result<Value, Stop>
    {
        let was_detached = std::mem::replace(&mut self.is_detached, true);
        let position = self.position;
        let bits = self.bits.take();
        let endian = self.endian;
        let placed = self.place_one(super::nodes::Label::Nothing, concrete, arguments);
        self.position = position;
        self.endian = endian;
        self.is_detached = was_detached;
        self.bits = bits;
        let (node, _): (Option<NodeId>, _) = placed?;
        return Ok(node.map_or(Value::Nothing, Value::Field));
    }
}
