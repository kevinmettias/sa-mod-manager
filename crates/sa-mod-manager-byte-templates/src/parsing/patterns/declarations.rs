//! Variables and fields: `be u32 count @ 0x10 [[comment("x")]]`.

use super::{Context, Parser};
use crate::fault::{Place, Refusal};
use crate::syntax::{Attribute, Declaration, Expression, Role, Statement, StatementKind, TypeUse};
use crate::words::Word;

/// What stands behind the name of a declared thing.
struct Behind
{
    pointer: Option<TypeUse>,
    bits: Option<Expression>,
    at: Option<Expression>,
    section: Option<Expression>,
    initial: Option<Expression>,
    role: Option<Role>,
    attributes: Vec<Attribute>,
}

impl Parser<'_>
{
    /// One or more things that are declared, or an expression that stands alone.
    pub(super) fn pattern_declaration_or_values(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        return self.declared_or_done(into, false);
    }

    /// Only one of them, where a comma goes on to something else.
    pub(in crate::parsing) fn pattern_declaration_or_value(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        return self.declared_or_done(into, true);
    }

    fn declared_or_done(&mut self, into: &mut Vec<Statement>, is_only_one: bool) -> Result<(), Refusal>
    {
        let place = self.place();
        let role = self.role_before();
        if self.context == Context::Bits && role.is_none() && self.is_untyped_bits()
        {
            let is_signed = self.take_word("signed");
            if !is_signed && matches!(self.ahead(1), Word::Name(_))
            {
                self.take_word("unsigned");
            }
            let type_use = self.bits_type(is_signed, place);
            return self.declared(&type_use, role, is_only_one, into);
        }
        if role.is_none() && !self.begins_declaration()
        {
            return self.lone_value(place, into);
        }
        let type_use = self.pattern_type()?;
        return self.declared(&type_use, role, is_only_one, into);
    }

    /// `const`, `in` or `out` before the type.
    fn role_before(&mut self) -> Option<Role>
    {
        if !matches!(self.ahead(1), Word::Name(_))
        {
            return None;
        }
        let role = match self.text_here()
        {
            "const" => Role::Constant,
            "in" => Role::Input,
            "out" => Role::Output,
            _ => return None,
        };
        self.advance();
        return Some(role);
    }

    /// `name : 4`, `signed name : 4` or `padding : 4`
    fn is_untyped_bits(&self) -> bool
    {
        let is_named = |count: usize| return matches!(self.ahead(count), Word::Name(_));
        let is_signed_or_not = matches!(self.text_here(), "signed" | "unsigned") && is_named(1) && self.is_mark_ahead(2, ":");
        return is_signed_or_not || (is_named(0) && self.is_mark_ahead(1, ":"));
    }

    fn begins_declaration(&self) -> bool
    {
        if matches!(self.text_here(), "be" | "le") && matches!(self.ahead(1), Word::Name(_))
        {
            return true;
        }
        let Some((path, words)) = self.path_ahead() else
        {
            return false;
        };
        let after = words.saturating_add(1);
        return match self.ahead(words)
        {
            Word::Name(_) | Word::Mark("<") => true,
            Word::Mark("*") => matches!(self.ahead(after), Word::Name(_)) && (self.is_mark_ahead(after.saturating_add(1), ":") || self.is_mark_ahead(after.saturating_add(1), "[")),
            Word::Mark("[") if self.is_mark_ahead(after, "[") => self.known_type(&path).is_some(),
            Word::Mark("[" | ";" | "@") => self.known_type(&path).is_some(),
            _ => false,
        };
    }

    fn declared(&mut self, type_use: &TypeUse, role: Option<Role>, is_only_one: bool, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        loop
        {
            let place = self.place();
            let is_pointer = self.take_mark("*");
            let mut name = self.name_here();
            if name.is_some()
            {
                self.advance();
            }
            if name.is_some_and(|name| return self.text_of(name) == "padding")
            {
                name = None;
            }
            let size = self.array_size()?;
            let behind = self.behind_name(is_pointer)?;
            if is_pointer && behind.pointer.is_none()
            {
                return self.refuse(format!("expected `:` and the type of the pointer here, but found {}", self.found()));
            }
            let role = self.role_of(role.or(behind.role), &behind, place)?;
            if let (Some(own), true) = (name, role != Role::Placed && self.context == Context::Top && self.space != self.file_space)
            {
                // From everywhere but its namespace a variable is called by its full name.
                let full = self.full_name(self.text_of(own));
                name = Some(self.preparation.names.of(&full));
                self.variables.insert(full);
            }
            let Behind { pointer, bits, at, section, initial, attributes, .. } = behind;
            let declaration =
                Declaration { name, type_use: type_use.clone(), role, size, pointer, bits, at, section, initial, arguments: Vec::new(), attributes };
            into.push(Statement { kind: StatementKind::Declare(Box::new(declaration)), place });
            if is_only_one || !self.take_mark(",")
            {
                return Ok(());
            }
        }
    }

    fn role_of(&self, said: Option<Role>, behind: &Behind, place: Place) -> Result<Role, Refusal>
    {
        if behind.at.is_some()
        {
            return Ok(Role::Placed);
        }
        if let Some(role) = said
        {
            if role == Role::Constant && behind.initial.is_none()
            {
                return Err(Refusal::new(place, "expected `=` and a value here, since a constant is never given one later"));
            }
            return Ok(role);
        }
        let is_in_file = matches!(self.context, Context::Group | Context::Bits) && behind.initial.is_none();
        return Ok(if is_in_file { Role::Placed } else { Role::Local });
    }

    fn behind_name(&mut self, is_pointer: bool) -> Result<Behind, Refusal>
    {
        let mut behind = Behind { pointer: None, bits: None, at: None, section: None, initial: None, role: None, attributes: self.pattern_attributes()? };
        if self.take_mark(":")
        {
            if self.context == Context::Bits && !is_pointer
            {
                behind.bits = Some(self.expression()?);
            }
            else
            {
                behind.pointer = Some(self.pattern_type()?);
            }
        }
        if self.take_mark("@")
        {
            behind.at = Some(self.value()?);
            if self.take_word("in")
            {
                behind.section = Some(self.value()?);
            }
        }
        else if self.take_word("in")
        {
            behind.role = Some(Role::Input);
        }
        else if self.take_word("out")
        {
            behind.role = Some(Role::Output);
        }
        if self.take_mark("=")
        {
            behind.initial = Some(self.value()?);
        }
        behind.attributes.append(&mut self.pattern_attributes()?);
        return Ok(behind);
    }
}
