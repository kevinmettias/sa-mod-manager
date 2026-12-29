//! Variables that are declared, and fields that are placed.

use super::arrays;
use super::frames::{FrameKind, Hold, Variable};
use super::nodes::{Label, NodeId, Shape};
use super::placing::nothing_of;
use super::types::{Concrete, Extent, Kind};
use super::values::Value;
use super::{Flow, Machine, Stop};
use crate::names::Name;
use crate::outcome::Level;
use crate::syntax::{AttributeKind, Declaration, Role, Scalar};

impl<'t> Machine<'t>
{
    pub(super) fn declare_or_place(&mut self, declaration: &'t Declaration) -> Result<Flow, Stop>
    {
        // A function that makes the text shown for a field may leave `local` out for the text it builds.
        let is_variable = self.is_dressing && self.is_template() && declaration.at.is_none();
        if declaration.role != Role::Placed || is_variable
        {
            self.declare_variable(declaration)?;
            return Ok(Flow::Next);
        }
        if let Some(section) = &declaration.section
        {
            let number = self.whole(section)?;
            if number != 0
            {
                return self.place_in_section(declaration, number);
            }
        }
        let position = self.position;
        let bits = self.bits;
        if let Some(at) = &declaration.at
        {
            let address = self.whole(at)?;
            self.position = self.place_at(address)?;
            self.bits = None;
        }
        let flow = self.place_and_dress(declaration)?;
        let stays = declaration.attributes.iter().any(|attribute| return attribute.kind == AttributeKind::NoAddress);
        // What the template itself puts somewhere is where it goes on. In a structure it is not.
        let comes_back = declaration.at.is_some() && !self.is_at_top();
        if comes_back || stays
        {
            self.position = position;
            self.bits = bits;
        }
        else
        {
            self.go_back_in_union();
        }
        return Ok(flow);
    }

    /// Places something where the template is now, with everything that is said about it.
    pub(super) fn place_and_dress(&mut self, declaration: &'t Declaration) -> Result<Flow, Stop>
    {
        let at = self.position;
        let (node, flow) = self.place_declared(declaration)?;
        if let Some(node) = node
        {
            self.fix_declared_size(at, node, declaration)?;
            self.remember(declaration, node);
            self.dress(node, &declaration.attributes)?;
        }
        return Ok(flow);
    }

    fn fix_declared_size(&mut self, at: u64, node: NodeId, declaration: &'t Declaration) -> Result<(), Stop>
    {
        if !declaration.attributes.iter().any(|attribute| return attribute.kind == AttributeKind::Size)
        {
            return Ok(());
        }
        self.frames.push(super::Frame::new(FrameKind::Group, node));
        let fixed = self.fix_size(at, node, &declaration.attributes);
        self.frames.pop();
        fixed?;
        self.nodes.get_mut(node).length = self.position.saturating_sub(at);
        return Ok(());
    }

    /// Something placed by a function is one of its variables too.
    fn remember(&mut self, declaration: &Declaration, node: NodeId)
    {
        let Some(name) = declaration.name else
        {
            return;
        };
        if let Some(frame) = self.frame().filter(|frame| return frame.kind == FrameKind::Function)
        {
            frame.declare(name, Variable { value: Value::Field(node), hold: Hold::Reference, role: Role::Placed });
        }
    }

    /// In a union every member begins at the same place.
    fn go_back_in_union(&mut self)
    {
        let position = self.position;
        let Some((start, furthest)) = self.frame().and_then(|frame| return frame.union.as_mut()) else
        {
            return;
        };
        *furthest = position.max(*furthest);
        self.position = *start;
        self.bits = None;
    }

    fn place_declared(&mut self, declaration: &'t Declaration) -> Result<(Option<NodeId>, Flow), Stop>
    {
        let concrete = self.resolve(&declaration.type_use)?;
        let label = declaration.name.map_or(Label::Nothing, Label::Name);
        if let Some(bits) = &declaration.bits
        {
            let count = self.whole(bits)?;
            return Ok((self.place_bits(declaration.name, &concrete, count)?, Flow::Next));
        }
        let extent = match &declaration.size
        {
            Some(size) => Some(self.extent(size)?),
            None => None,
        };
        if let Some(address) = &declaration.pointer
        {
            let address = self.resolve(address)?;
            let node = self.place_pointer(declaration.name, &address, &concrete, extent, &declaration.attributes)?;
            return Ok((Some(node), Flow::Next));
        }
        return match extent
        {
            Some(extent) => self.place_array(label, &concrete, extent, &declaration.arguments),
            None => self.place_one(label, &concrete, &declaration.arguments),
        };
    }

    fn declare_variable(&mut self, declaration: &'t Declaration) -> Result<(), Stop>
    {
        let Some(name) = declaration.name else
        {
            return Ok(());
        };
        let concrete = self.resolve(&declaration.type_use)?;
        if let Some(size) = &declaration.size
        {
            let extent = self.extent(size)?;
            return self.declare_list(name, declaration, &concrete, extent);
        }
        let mut hold = self.hold_of(&concrete)?;
        let given = match (&declaration.initial, declaration.role)
        {
            (initial, Role::Input) => match (self.input(name, matches!(hold, Hold::Text)), initial)
            {
                (Some(given), _) => Some(given),
                (None, Some(initial)) => Some(self.evaluate(initial)?),
                (None, None) => {
                    let text = self.program.names.text(name);
                    self.say(Level::Warning, format!("`{text}` was not given"));
                    None
                }
            },
            (Some(initial), _) => Some(self.evaluate(initial)?),
            (None, _) => None,
        };
        let value = match given
        {
            Some(value) => self.held(value, &hold)?,
            None => match (&hold, &concrete.kind)
            {
                (Hold::Plain(scalar), _) => nothing_of(*scalar),
                (Hold::Entry(id, _), _) => Value::Entry(*id, 0),
                (Hold::Text, _) => Value::text(""),
                (_, Kind::Group(..) | Kind::Bits(..)) => {
                    hold = Hold::Anything;
                    self.make_detached(&concrete, &declaration.arguments)?
                }
                (_, Kind::Row(of, extent)) => return self.declare_list(name, declaration, of, *extent),
                _ => Value::Nothing,
            },
        };
        self.keep(name, declaration, value, hold)?;
        return Ok(());
    }

    fn keep(&mut self, name: Name, declaration: &'t Declaration, value: Value, hold: Hold) -> Result<(), Stop>
    {
        if declaration.attributes.iter().any(|attribute| return attribute.kind == AttributeKind::Export) && !self.is_detached
        {
            // It is in no place of the file, but whoever looks at the fields shall see it.
            let shown = self.shown_plainly(&value);
            let node = self.add_node(Label::Name(name), declaration.type_use.label, self.position, 0, Shape::Bytes)?;
            let extra = self.nodes.extra(node);
            extra.shown = Some(std::rc::Rc::from(shown));
            extra.value = Some(value.clone());
            self.dress(node, &declaration.attributes)?;
        }
        if let Some(frame) = self.frame()
        {
            frame.declare(name, Variable { value, hold, role: declaration.role });
        }
        return Ok(());
    }

    fn declare_list(&mut self, name: Name, declaration: &'t Declaration, of: &Concrete<'t>, extent: Extent<'t>) -> Result<(), Stop>
    {
        let count = match extent
        {
            Extent::Count(count) => count,
            Extent::Open => 0,
            Extent::While(_) => return Err(self.fault("only a field can be an array that goes on while something holds")),
        };
        let scalar = match &of.kind
        {
            Kind::Plain(scalar) => *scalar,
            Kind::Entry(id) => self.enumeration(*id)?.scalar,
            Kind::Ended(_) | Kind::Str | Kind::Auto => {
                // Each entry can be a text of its own.
                let length = usize::try_from(count).unwrap_or(usize::MAX);
                self.pay_for(length.saturating_mul(size_of::<Value>()))?;
                let empty = if matches!(of.kind, Kind::Auto) { Value::Whole(0) } else { Value::text("") };
                let mut entries = vec![empty; length];
                if let Some(initial) = &declaration.initial
                {
                    if let Value::Row(given) = self.plain_of(initial)?
                    {
                        let more = given.iter().skip(entries.len()).cloned().collect::<Vec<Value>>();
                        for (own, given) in entries.iter_mut().zip(given.iter())
                        {
                            *own = given.clone();
                        }
                        entries.extend(more);
                    }
                }
                return self.keep(name, declaration, Value::Row(std::rc::Rc::new(entries)), Hold::Reference);
            }
            _ => return Err(self.fault("only plain values and texts can be in a list of the template")),
        };
        let empty = self.empty_row(scalar, count)?;
        let Some(initial) = &declaration.initial else
        {
            let hold = if matches!(empty, Value::Text(_)) { Hold::Text } else { Hold::Row(scalar) };
            return self.keep(name, declaration, empty, hold);
        };
        let mut given = self.plain_of(initial)?;
        if let Value::Text(_) = given
        {
            return self.keep(name, declaration, given, Hold::Text);
        }
        if self.is_template() && given.whole().is_some()
        {
            // `local int sizes[4] = 0;` is only the first of them.
            given = Value::Row(std::rc::Rc::new(vec![given]));
        }
        let Value::Row(listed) = self.held(given, &Hold::Row(scalar))? else
        {
            return Ok(());
        };
        let value = arrays::laid_over(empty, &listed);
        let hold = if matches!(value, Value::Text(_)) { Hold::Text } else { Hold::Row(scalar) };
        return self.keep(name, declaration, value, hold);
    }

    /// What a variable of a type keeps of what it is given.
    pub(super) fn hold_of(&mut self, concrete: &Concrete<'t>) -> Result<Hold, Stop>
    {
        return Ok(match &concrete.kind
        {
            Kind::Plain(scalar) => Hold::Plain(*scalar),
            Kind::Ended(_) | Kind::Str => Hold::Text,
            Kind::Entry(id) => Hold::Entry(id.0, self.enumeration(*id)?.scalar),
            Kind::Library(library, _) => library.scalar().map_or(Hold::Anything, Hold::Plain),
            Kind::Row(of, _) if matches!(of.kind, Kind::Plain(Scalar::Character { .. })) => Hold::Text,
            _ => Hold::Anything,
        });
    }
}
