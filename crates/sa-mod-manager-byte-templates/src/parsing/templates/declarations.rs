//! Variables and fields: `local int i = 5;`, `uint flags : 4 <format=hex>;`

use super::super::{Context, Parser};
use crate::fault::Refusal;
use crate::syntax::{ArraySize, Declaration, Role, Statement, StatementKind, TypeUse};

impl Parser<'_>
{
    /// What stands behind the type, with commas between.
    pub(super) fn template_declared(&mut self, type_use: &TypeUse, role: Role, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        loop
        {
            let place = self.place();
            let name = if self.is_mark(":") { None } else { Some(self.expect_name("the name of a variable")?) };
            let mut arguments = if self.is_mark("(") { self.arguments()? } else { Vec::new() };
            let size = self.template_size()?;
            if self.is_mark("(") && arguments.is_empty()
            {
                arguments = self.arguments()?;
            }
            let bits = if self.take_mark(":") { Some(self.width_of_bits()?) } else { None };
            let mut attributes = self.template_attributes()?;
            let initial = if self.take_mark("=") { Some(self.expression()?) } else { None };
            attributes.append(&mut self.template_attributes()?);
            // A file is only read here, so what is given a value can only be a local one.
            let role = if role == Role::Placed && initial.is_some() && self.context == Context::Function { Role::Local } else { role };
            let declaration = Declaration {
                name,
                type_use: type_use.clone(),
                role,
                size,
                pointer: None,
                bits,
                at: None,
                section: None,
                initial,
                arguments,
                attributes,
            };
            into.push(Statement { kind: StatementKind::Declare(Box::new(declaration)), place });
            if !self.take_mark(",")
            {
                return Ok(());
            }
        }
    }

    pub(super) fn template_size(&mut self) -> Result<Option<ArraySize>, Refusal>
    {
        if !self.take_mark("[")
        {
            return Ok(None);
        }
        if self.take_mark("]")
        {
            return Ok(Some(ArraySize::Open));
        }
        let size = self.expression()?;
        self.expect_mark("]")?;
        return Ok(Some(ArraySize::Count(size)));
    }
}
