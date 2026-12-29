//! What the attributes of a field do to it.

use super::frames::{Frame, FrameKind};
use super::nodes::{NodeId, Shape};
use super::values::Value;
use super::{Machine, Stop};
use crate::fault::Refusal;
use crate::outcome::Level;
use crate::syntax::{Attribute, AttributeKind, Callee, ExpressionKind};
use std::rc::Rc;

/// The longest name, comment or shown text of a field.
const MOST_SHOWN: usize = 4096;

impl<'t> Machine<'t>
{
    /// Does something that may fail without ending the run. After a fault everything that
    /// was begun is taken for ended.
    pub(super) fn attempt<Found>(&mut self, act: impl FnOnce(&mut Self) -> Result<Found, Stop>) -> Result<Result<Found, Box<Refusal>>, Stop>
    {
        let frames = self.frames.len();
        let indices = self.indices.len();
        let depth = self.depth;
        let position = self.position;
        let endian = self.endian;
        let bits = self.bits;
        let was_detached = self.is_detached;
        return match act(self)
        {
            Ok(found) => Ok(Ok(found)),
            Err(Stop::Fault(refusal)) => {
                self.frames.truncate(frames);
                self.indices.truncate(indices);
                self.depth = depth;
                self.position = position;
                self.endian = endian;
                self.bits = bits;
                self.is_detached = was_detached;
                self.next_parent = None;
                Ok(Err(refusal))
            }
            Err(stop) => Err(stop),
        };
    }

    /// Works the attributes of a field out, with the field and its members in sight.
    pub(super) fn dress(&mut self, node: NodeId, attributes: &'t [Attribute]) -> Result<(), Stop>
    {
        if attributes.is_empty()
        {
            return Ok(());
        }
        self.frames.push(Frame::new(FrameKind::Group, node));
        let dressed = self.dress_inside(node, attributes);
        self.frames.pop();
        return dressed;
    }

    /// The same where the members are in sight already.
    pub(super) fn dress_inside(&mut self, node: NodeId, attributes: &'t [Attribute]) -> Result<(), Stop>
    {
        if attributes.is_empty()
        {
            return Ok(());
        }
        self.nodes.extra(node).attributes.push(attributes);
        let behind = std::mem::replace(&mut self.position, self.nodes.get(node).at);
        let bits = self.bits.take();
        let was_dressing = std::mem::replace(&mut self.is_dressing, true);
        // A shown text is made of the value as it is after it was transformed.
        let is_first = |attribute: &&Attribute| return attribute.kind == AttributeKind::Transform;
        let rest = attributes.iter().filter(|attribute| return attribute.kind != AttributeKind::Transform);
        for attribute in attributes.iter().filter(is_first).chain(rest)
        {
            self.place = attribute.place;
            if let Err(refusal) = self.attempt(|machine| return machine.apply(node, attribute))?
            {
                // A text that cannot be shown is no reason to stop reading.
                let fault = refusal.into_fault(&self.program.files);
                self.say(Level::Warning, fault.to_string());
            }
        }
        self.position = behind;
        self.bits = bits;
        self.is_dressing = was_dressing;
        return Ok(());
    }

    fn apply(&mut self, node: NodeId, attribute: &'t Attribute) -> Result<(), Stop>
    {
        match attribute.kind
        {
            AttributeKind::Color => {
                let value = self.attribute_value(node, attribute)?.unwrap_or(Value::Nothing);
                let color = match &value
                {
                    Value::Text(text) => color_of_text(&String::from_utf8_lossy(text)),
                    other => other.whole().and_then(|number| return u32::try_from(number).ok()).map(|number| return low_bytes(number.swap_bytes() >> 8)),
                };
                let color = color.ok_or_else(|| return self.fault("this is no colour; one is written like \"FF8800\""))?;
                self.nodes.get_mut(node).color = Some(color);
            }
            AttributeKind::ColorOfTemplate => {
                let number = self.attribute_value(node, attribute)?.and_then(|value| return value.whole());
                self.nodes.get_mut(node).color = number.and_then(color_of_number);
            }
            AttributeKind::Name => {
                let name = self.attribute_text(node, attribute)?;
                self.nodes.extra(node).name = Some(name);
            }
            AttributeKind::Comment => {
                let comment = self.attribute_text(node, attribute)?;
                self.nodes.extra(node).comment = Some(comment);
            }
            AttributeKind::Format => {
                let shown = self.attribute_text(node, attribute)?;
                self.nodes.extra(node).shown = Some(shown);
            }
            AttributeKind::Radix => {
                if let Some(ExpressionKind::Name(name, _)) = attribute.arguments.first().map(|argument| return &argument.kind)
                {
                    let name = self.program.names.text(*name);
                    let radix = match name
                    {
                        "hex" => 16,
                        "octal" => 8,
                        "binary" => 2,
                        _ => return Ok(()),
                    };
                    self.show_in_radix(node, radix)?;
                }
            }
            AttributeKind::Transform => {
                if let Some(value) = self.attribute_value(node, attribute)?
                {
                    let value = self.plain(value)?;
                    self.nodes.extra(node).value = Some(value);
                }
            }
            AttributeKind::Hidden => {
                let is_hidden = self.attribute_value(node, attribute)?.is_none_or(|value| return value.is_true());
                self.nodes.extra(node).is_hidden = is_hidden;
            }
            AttributeKind::Inline => self.nodes.extra(node).is_inline = true,
            AttributeKind::Export
            | AttributeKind::Size
            | AttributeKind::NoAddress
            | AttributeKind::BitOrder
            | AttributeKind::PointerBase
            | AttributeKind::Other => {}
        }
        return Ok(());
    }

    /// Shows a number as `0x1F`, `0o17` or `0b101`.
    pub(crate) fn show_in_radix(&mut self, node: NodeId, radix: u32) -> Result<(), Stop>
    {
        if matches!(self.nodes.get(node).shape, Shape::Row { .. } | Shape::Text { .. })
        {
            return Ok(());
        }
        let value = self.plain(Value::Field(node))?;
        if let (Some(number), false) = (value.whole(), matches!(value, Value::Real(_)))
        {
            // A negative number is shown as the bits it has.
            let bits = u32::try_from(self.nodes.get(node).length).unwrap_or(16).saturating_mul(8).min(128);
            let raw = number.cast_unsigned() & u128::MAX.checked_shr(128_u32.saturating_sub(bits)).unwrap_or_default();
            let shown = match radix
            {
                16 => format!("{raw:#X}"),
                8 => format!("{raw:#o}"),
                2 => format!("{raw:#b}"),
                _ => number.to_string(),
            };
            self.nodes.extra(node).shown = Some(Rc::from(shown));
        }
        return Ok(());
    }

    /// The first argument of an attribute. A function is called with the field.
    pub(super) fn attribute_value(&mut self, node: NodeId, attribute: &'t Attribute) -> Result<Option<Value>, Stop>
    {
        let Some(argument) = attribute.arguments.first() else
        {
            return Ok(None);
        };
        let ExpressionKind::Function(callee, _) = &argument.kind else
        {
            return self.evaluate(argument).map(Some);
        };
        if matches!(self.program.callees.get(*callee), Some(Callee::Unknown(_)))
        {
            // It may be a variable, or it is said that there is no such function.
            return self.evaluate(argument).map(Some);
        }
        return self.call(*callee, vec![Value::Field(node)]).map(Some);
    }

    fn attribute_text(&mut self, node: NodeId, attribute: &'t Attribute) -> Result<Rc<str>, Stop>
    {
        let value = self.attribute_value(node, attribute)?.unwrap_or(Value::Nothing);
        let text = self.shown_plainly(&value);
        self.pay_for(text.len())?;
        let end = text.char_indices().map(|(index, _)| return index).take_while(|index| return *index <= MOST_SHOWN).last().unwrap_or_default();
        return Ok(Rc::from(if text.len() > MOST_SHOWN { text.get(..end).unwrap_or_default() } else { &text }));
    }

    /// The attribute of a field with this name.
    pub(crate) fn attribute_of(&self, node: NodeId, name: &str) -> Option<&'t Attribute>
    {
        let name = self.program.names.find(name)?;
        let extra = self.nodes.get(node).extra.as_ref()?;
        return extra.attributes.iter().flat_map(|own| return own.iter()).find(|own| return own.name == name);
    }

    /// What an attribute of a field was given.
    pub(crate) fn argument_of_attribute(&mut self, node: NodeId, name: &str, index: usize) -> Result<Value, Stop>
    {
        let argument = self.attribute_of(node, name).and_then(|attribute| return attribute.arguments.get(index));
        let Some(argument) = argument else
        {
            return Ok(Value::text(""));
        };
        self.frames.push(Frame::new(FrameKind::Group, node));
        let value = self.evaluate(argument);
        self.frames.pop();
        return value;
    }

    /// What `[[pointer_base("function")]]` adds to where a pointer points.
    pub(super) fn pointer_base(&mut self, node: NodeId, attributes: &'t [Attribute], given: i128) -> Result<i128, Stop>
    {
        let Some(attribute) = attributes.iter().find(|attribute| return attribute.kind == AttributeKind::PointerBase) else
        {
            return Ok(0);
        };
        self.place = attribute.place;
        let Some(ExpressionKind::Function(callee, _)) = attribute.arguments.first().map(|argument| return &argument.kind) else
        {
            return Err(self.fault("`pointer_base` takes the name of a function"));
        };
        self.frames.push(Frame::new(FrameKind::Group, node));
        let base = self.call(*callee, vec![Value::Whole(given)]);
        self.frames.pop();
        let base = base?;
        return Ok(self.plain(base)?.whole().unwrap_or_default());
    }
}

fn low_bytes(number: u32) -> [u8; 3]
{
    let [red, green, blue, _] = number.to_le_bytes();
    return [red, green, blue];
}

/// A colour of a template has red in its lowest byte. One with something in the highest
/// byte stands for none.
pub(crate) fn color_of_number(number: i128) -> Option<[u8; 3]>
{
    return u32::try_from(number).ok().filter(|number| return *number <= 0x00FF_FFFF).map(low_bytes);
}

/// `FF8800`, with or without `#` and with or without how much of it can be seen through.
fn color_of_text(text: &str) -> Option<[u8; 3]>
{
    let digits = text.trim().trim_start_matches('#');
    let number = u32::from_str_radix(digits.get(..6)?, 16).ok()?;
    return Some(low_bytes(number.swap_bytes() >> 8));
}
