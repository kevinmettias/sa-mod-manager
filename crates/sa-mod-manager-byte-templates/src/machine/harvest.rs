//! From the fields as the machine kept them to the tree that is handed out.

use super::nodes::{Label, Node, NodeId, Nodes, Shape};
use super::values::Value;
use super::Machine;
use crate::field::{Field, FieldValue};
use crate::names::Name;
use sa_mod_manager_byte_editing::values::ValueKind;
use std::collections::HashMap;
use std::sync::Arc;

impl Machine<'_>
{
    /// Everything that was placed. The nodes are taken apart on the way.
    pub(super) fn harvest(&mut self) -> Vec<Field>
    {
        return self.fields_in(Nodes::ROOT, None);
    }

    fn fields_in(&mut self, parent: NodeId, color: Option<[u8; 3]>) -> Vec<Field>
    {
        let children = std::mem::take(&mut self.nodes.get_mut(parent).children);
        let is_numbered = self.is_template() && matches!(self.nodes.get(parent).shape, Shape::Group);
        let mut same = if is_numbered { self.counted(&children) } else { HashMap::new() };
        let mut fields = Vec::with_capacity(children.len());
        for child in children
        {
            let own = self.nodes.get(child);
            if own.section != 0
            {
                continue;
            }
            let is_inline = own.extra.as_ref().is_some_and(|extra| return extra.is_inline) && matches!(own.shape, Shape::Group | Shape::List);
            let color = own.color.or(color);
            if is_inline
            {
                fields.append(&mut self.fields_in(child, color));
                continue;
            }
            let number = match own.label
            {
                // Several fields of one name are an array to the template.
                Label::Name(name) => same.get_mut(&name).map(|next| {
                    let number = *next;
                    *next = next.saturating_add(1);
                    return number;
                }),
                _ => None,
            };
            let field = self.field(child, number, color);
            fields.extend(self.cut_to_file(field));
        }
        return fields;
    }

    /// The names that several of the children have, each with the number of the first.
    fn counted(&self, children: &[NodeId]) -> HashMap<Name, u64>
    {
        let mut counts: HashMap<Name, u64> = HashMap::new();
        for child in children
        {
            if let Label::Name(name) = self.nodes.get(*child).label
            {
                let count = counts.entry(name).or_default();
                *count = count.saturating_add(1);
            }
        }
        return counts.into_iter().filter(|(_, count)| return *count > 1).map(|(name, _)| return (name, 0)).collect();
    }

    fn field(&mut self, id: NodeId, number: Option<u64>, color: Option<[u8; 3]>) -> Field
    {
        let (value, found) = self.field_value(id);
        let children = self.fields_in(id, color);
        let node = self.nodes.get(id);
        let extra = node.extra.as_deref();
        let own_name = extra.and_then(|extra| return extra.name.as_ref()).map(|name| return name.to_string());
        let name = own_name.unwrap_or_else(|| return self.name_of(node, number));
        let type_name = self.type_name_of(node, children.len());
        return Field {
            name,
            type_name,
            at: node.at,
            length: node.length,
            value,
            shown: extra.and_then(|extra| return extra.shown.as_ref()).map(|shown| return shown.to_string()).or(found),
            color,
            comment: extra.and_then(|extra| return extra.comment.as_ref()).map(|comment| return comment.to_string()),
            is_hidden: extra.is_some_and(|extra| return extra.is_hidden),
            children,
        };
    }

    fn name_of(&self, node: &Node<'_>, number: Option<u64>) -> String
    {
        let text = |name: Name| return self.program.names.text(name);
        return match (node.label, number)
        {
            (Label::Name(name), Some(number)) => format!("{}[{number}]", text(name)),
            (Label::Name(name), None) => text(name).to_string(),
            (Label::Index(index), _) => format!("[{index}]"),
            (Label::Target(name), _) => format!("*{}", name.map_or("", text)),
            (Label::Nothing, _) => text(node.type_name).to_string(),
        };
    }

    fn type_name_of(&self, node: &Node<'_>, children: usize) -> String
    {
        let name = self.program.names.text(node.type_name);
        return match node.shape
        {
            Shape::List => format!("{name}[{children}]"),
            Shape::Row { count, .. } => format!("{name}[{count}]"),
            Shape::Text { bytes, is_ended: false, .. } => format!("{name}[{}]", node.length.checked_div(u64::from(bytes)).unwrap_or_default()),
            Shape::Pointer { .. } => format!("{name}*"),
            _ => name.to_string(),
        };
    }

    /// What the field is, and how it is shown when its kind does not say that.
    fn field_value(&mut self, id: NodeId) -> (FieldValue, Option<String>)
    {
        let node = self.nodes.get(id);
        let own = node.extra.as_ref().and_then(|extra| return extra.value.clone()).filter(|value| return !matches!(value, Value::Field(_)));
        let mut shown = own.map(|value| return self.shown_plainly(&value));
        let shape = self.nodes.get(id).shape.clone();
        let value = match shape
        {
            Shape::Group | Shape::List => FieldValue::Group,
            Shape::Bytes => FieldValue::One(ValueKind::Bytes),
            Shape::Plain(scalar, endian) => {
                let kind = scalar.value_kind(endian);
                if kind == ValueKind::Bytes && shown.is_none()
                {
                    shown = Some(self.shown_plainly(&Value::Field(id)));
                }
                if scalar == crate::syntax::Scalar::Flag { FieldValue::Flag(kind) } else { FieldValue::One(kind) }
            }
            Shape::Text { kind, .. } => FieldValue::One(ValueKind::Text(kind)),
            Shape::Row { scalar, endian, count } => FieldValue::Row { kind: scalar.value_kind(endian), count },
            Shape::Entry { id: owner, scalar, endian } => {
                let value = self.value_of(id).ok().and_then(|value| return value.whole());
                let table = self.enumeration(owner).ok();
                let name = value.and_then(|value| return table.as_ref()?.name_of(value));
                FieldValue::Enumerated {
                    kind: scalar.value_kind(endian),
                    name: name.map(|name| return self.program.names.text(name).to_string()),
                    choices: table.map_or_else(Arc::default, |table| return Arc::clone(&table.choices)),
                }
            }
            Shape::Bits(field) => {
                let meaning = field.meaning();
                let name = field.entry.and_then(|owner| {
                    let table = self.enumeration(owner).ok()?;
                    return table.name_of(meaning.whole()?);
                });
                if shown.is_none() && (meaning.whole().is_some_and(|whole| return whole < 0) || matches!(meaning, Value::Flag(_)))
                {
                    shown = Some(self.shown_plainly(&meaning));
                }
                FieldValue::Bits {
                    kind: field.unit.map_or(ValueKind::Bytes, |unit| return unit.value_kind(field.endian)),
                    from: field.from,
                    count: field.count,
                    value: field.value,
                    name: name.map(|name| return self.program.names.text(name).to_string()),
                }
            }
            Shape::Pointer { scalar, endian, to } => FieldValue::Pointer { kind: scalar.value_kind(endian), to },
        };
        return (value, shown);
    }
}
