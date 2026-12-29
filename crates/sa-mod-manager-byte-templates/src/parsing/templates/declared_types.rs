//! Types that are declared, often in the middle of a statement that uses them at once.

use super::super::{Context, Parser};
use crate::fault::{Place, Refusal};
use crate::syntax::{ArraySize, Attribute, EnumEntry, Group, TypeBase, TypeId, TypeKind, TypeUse};

impl Parser<'_>
{
    /// `struct Name (int count) { ... }`, of which every part but the first may be missing.
    pub(super) fn group_type(&mut self, is_union: bool) -> Result<TypeUse, Refusal>
    {
        let place = self.place();
        self.advance();
        let mut attributes = self.template_attributes()?;
        let name = self.name_here();
        if name.is_some()
        {
            self.advance();
        }
        attributes.append(&mut self.template_attributes()?);
        let is_declared_here = self.is_mark("{") || (self.is_mark("(") && self.has_body_behind_brackets());
        if !is_declared_here
        {
            return self.named_type(name.map(|name| return self.text_of(name).to_string()), place);
        }
        let takes = if self.is_mark("(") { self.template_parameters()? } else { Vec::new() };
        let text = name.map_or(if is_union { "union" } else { "struct" }, |name| return self.text_of(name)).to_string();
        let id = self.announce(&text, name.is_some());
        let body = self.block_of(Context::Group)?;
        let kind = TypeKind::Group(Group { is_union, parents: Vec::new(), takes, body, file: None });
        return Ok(self.declare(id, kind, attributes, place));
    }

    fn has_body_behind_brackets(&self) -> bool
    {
        let mut at = 0_usize;
        while !self.is_mark_ahead(at, ")")
        {
            if self.is_mark_ahead(at, ";") || self.is_mark_ahead(at, "{") || *self.ahead(at) == crate::words::Word::End
            {
                return false;
            }
            at = at.saturating_add(1);
        }
        return self.is_mark_ahead(at.saturating_add(1), "{");
    }

    /// A type that is only named, before it is declared or after.
    fn named_type(&mut self, name: Option<String>, place: Place) -> Result<TypeUse, Refusal>
    {
        let Some(name) = name else
        {
            return self.refuse(format!("expected a name or `{{` here, but found {}", self.found()));
        };
        let base = match self.known_type(&name)
        {
            Some(base) => base,
            None if self.is_mark(";") => TypeBase::Declared(self.announce(&name, true)),
            None => self.late_type(name.clone()),
        };
        let label = self.preparation.names.of(&name);
        return Ok(TypeUse { base, endian: None, arguments: Vec::new(), label, place });
    }

    fn declare(&mut self, id: TypeId, kind: TypeKind, attributes: Vec<Attribute>, place: Place) -> TypeUse
    {
        let mut label = self.preparation.names.of("");
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.kind = kind;
            declaration.attributes = attributes;
            label = declaration.name;
        }
        return TypeUse { base: TypeBase::Declared(id), endian: None, arguments: Vec::new(), label, place };
    }

    /// `enum <uchar> Name { A, B = 5 }`
    pub(super) fn enum_type(&mut self) -> Result<TypeUse, Refusal>
    {
        let place = self.place();
        self.advance();
        let mut underlying = self.enum_width()?;
        let name = self.name_here();
        if name.is_some()
        {
            self.advance();
        }
        if underlying.is_none()
        {
            underlying = self.enum_width()?;
        }
        if !self.take_mark("{")
        {
            return self.named_type(name.map(|name| return self.text_of(name).to_string()), place);
        }
        let text = name.map_or("enum", |name| return self.text_of(name)).to_string();
        let id = self.announce(&text, name.is_some());
        let mut entries = Vec::new();
        while !self.take_mark("}")
        {
            let name = self.expect_name("the name of an entry")?;
            let from = if self.take_mark("=") { Some(self.value()?) } else { None };
            self.entries.insert(name, (id, entries.len()));
            entries.push(EnumEntry { name, from, to: None });
            if !self.take_mark(",")
            {
                self.expect_mark("}")?;
                break;
            }
        }
        let label = self.preparation.names.of("int");
        let int = TypeUse { base: super::known_types::of_width(4, true), endian: None, arguments: Vec::new(), label, place };
        let kind = TypeKind::Enumeration { underlying: underlying.unwrap_or(int), entries };
        return Ok(self.declare(id, kind, Vec::new(), place));
    }

    fn enum_width(&mut self) -> Result<Option<TypeUse>, Refusal>
    {
        if !self.take_mark("<")
        {
            return Ok(None);
        }
        let width = self.template_type()?;
        self.expect_closing_angle()?;
        return Ok(Some(width));
    }

    /// `typedef struct { ... } NAME <read=Read>;`, `typedef uint ROW[4];`
    pub(super) fn typedef(&mut self) -> Result<(), Refusal>
    {
        let is_local = self.take_word("local");
        let to = self.template_type()?;
        if self.is_mark(";")
        {
            // `typedef struct NAME { ... };` has said it all.
            return Ok(());
        }
        loop
        {
            let name = self.expect_name("a name for the type")?;
            let text = self.text_of(name).to_string();
            let size = self.template_size()?;
            let attributes = self.template_attributes()?;
            self.give_name(&to, &text, size, attributes);
            if let (true, Some(id)) = (is_local, self.type_ids.get(&text))
            {
                self.local_types.insert(*id);
            }
            if !self.take_mark(",")
            {
                return Ok(());
            }
        }
    }

    fn give_name(&mut self, to: &TypeUse, name: &str, size: Option<ArraySize>, attributes: Vec<Attribute>)
    {
        let label = self.preparation.names.of(name);
        let announced = self.type_ids.get(name).copied().filter(|id| return self.declaration(*id).is_some_and(|known| return matches!(known.kind, TypeKind::Announced)));
        if let (TypeBase::Declared(id), None) = (to.base, &size)
        {
            let has_own_name = self.type_ids.values().any(|known| return *known == id);
            if let Some(declaration) = self.declaration_of(id).filter(|_| return !has_own_name)
            {
                // A type without a name has only this one.
                declaration.name = label;
                declaration.attributes.extend(attributes);
                self.type_ids.insert(name.to_string(), id);
                if let Some(announced) = announced.and_then(|id| return self.declaration_of(id))
                {
                    // Whoever used the name before means this one.
                    announced.kind = TypeKind::Alias { to: to.clone(), size: None };
                }
                return;
            }
        }
        if matches!(to.base, TypeBase::Declared(id) if self.type_ids.get(name) == Some(&id)) && attributes.is_empty() && size.is_none()
        {
            return;
        }
        let id = self.announce(name, true);
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.kind = TypeKind::Alias { to: to.clone(), size };
            declaration.attributes = attributes;
        }
    }
}
