//! What only the templates of the 010 Editor say.

mod declarations;
mod declared_types;

use super::{Context, Parser, known_types};
use crate::dialect::Dialect;
use crate::fault::Refusal;
use crate::syntax::{Attribute, AttributeKind, Expression, ExpressionKind, Function, Parameter, Role, Statement, TypeBase, TypeUse};
use crate::words::Word;

impl Parser<'_>
{
    pub(super) fn template_file(&mut self) -> Result<(), Refusal>
    {
        while !self.is_at_end()
        {
            if self.is_mark("}")
            {
                return self.refuse("this `}` closes nothing");
            }
            let mut body = std::mem::take(&mut self.body);
            let read = self.statement(&mut body);
            self.body = body;
            read?;
        }
        return Ok(());
    }

    pub(super) fn template_statement(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        if self.take_word("typedef")
        {
            self.typedef()?;
            return self.expect_mark(";");
        }
        if self.is_mark("<")
        {
            // Attributes behind the `;` of what they are for belong to nothing.
            self.template_attributes()?;
            return self.expect_mark(";");
        }
        if self.begins_function(usize::from(self.is_word("local")))
        {
            self.take_word("local");
            return self.template_function();
        }
        self.template_declaration_or_values(into)?;
        return self.expect_mark(";");
    }

    /// Things that are declared, or expressions with commas between them.
    pub(super) fn template_declaration_or_values(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        let mut role = Role::Placed;
        loop
        {
            if self.take_word("local")
            {
                role = if role == Role::Placed { Role::Local } else { role };
            }
            else if self.take_word("const")
            {
                role = Role::Constant;
            }
            else
            {
                break;
            }
        }
        let is_type = matches!(self.text_here(), "struct" | "union" | "enum");
        if is_type || role != Role::Placed || self.begins_template_declaration()
        {
            let type_use = self.template_type()?;
            if is_type && self.is_mark(";")
            {
                return Ok(());
            }
            // What a script declares is its own. Only the members of a structure are placed in it.
            let is_own = self.dialect() == Dialect::Script && matches!(self.context, Context::Top | Context::Function);
            let role = if role == Role::Placed && is_own { Role::Local } else { role };
            return self.template_declared(&type_use, role, into);
        }
        loop
        {
            self.lone_value(self.place(), into)?;
            if !self.take_mark(",")
            {
                return Ok(());
            }
        }
    }

    /// Whether a type and the name of something stand here. Two names in a row are nothing else.
    fn begins_template_declaration(&self) -> bool
    {
        let is_known = |length: usize| return matches!(self.ahead(length), Word::Name(_)) || self.is_mark_ahead(length, ":");
        return self.type_end_ahead(0).is_some_and(is_known) || matches!((self.word(), self.ahead(1)), (Word::Name(_), Word::Name(_)));
    }

    /// How many words from here the type ends that begins `from` words from here, when one does.
    pub(super) fn type_end_ahead(&self, from: usize) -> Option<usize>
    {
        let end = self.plain_type_end_ahead(from)?;
        return Some(if self.is_open_array_ahead(end) { end.saturating_add(2) } else { end });
    }

    /// `char[] name`, which only stands for a text.
    fn is_open_array_ahead(&self, at: usize) -> bool
    {
        return self.is_mark_ahead(at, "[") && self.is_mark_ahead(at.saturating_add(1), "]") && matches!(self.ahead(at.saturating_add(2)), Word::Name(_));
    }

    fn plain_type_end_ahead(&self, from: usize) -> Option<usize>
    {
        let Word::Name(name) = self.ahead(from) else
        {
            return None;
        };
        let next = from.saturating_add(1);
        return match self.text_of(*name)
        {
            "struct" | "union" | "enum" => matches!(self.ahead(next), Word::Name(_)).then(|| return next.saturating_add(1)),
            "unsigned" | "signed" => Some(next.saturating_add(self.width_words_ahead(next))),
            "long" if self.is_word_ahead(next, "long") || self.is_word_ahead(next, "int") => Some(next.saturating_add(1)),
            "short" if self.is_word_ahead(next, "int") => Some(next.saturating_add(1)),
            path => self.known_type(path).map(|_| return next),
        };
    }

    /// How many words behind `unsigned` belong to the type. After the first one only those of
    /// C do, since `unsigned char uint8` gives a type the name `uint8`.
    fn width_words_ahead(&self, from: usize) -> usize
    {
        let is_width = |at: usize| {
            let Word::Name(name) = self.ahead(at) else
            {
                return false;
            };
            let text = self.text_of(*name);
            let is_plain = at == from && matches!(known_types::of_templates(text), Some(TypeBase::Plain(_)));
            return is_plain || matches!(text, "char" | "short" | "int" | "long");
        };
        return (from..from.saturating_add(3)).take_while(|at| return is_width(*at)).count();
    }

    /// A type, with everything that is in it when it is declared here.
    pub(super) fn template_type(&mut self) -> Result<TypeUse, Refusal>
    {
        let mut type_use = self.template_type_alone()?;
        if self.is_open_array_ahead(0)
        {
            self.skip(2);
            type_use.base = if matches!(type_use.base, TypeBase::Plain(scalar) if scalar.is_character()) { TypeBase::Str } else { TypeBase::Auto };
        }
        return Ok(type_use);
    }

    fn template_type_alone(&mut self) -> Result<TypeUse, Refusal>
    {
        self.check_nesting()?;
        let place = self.place();
        let word = self.text_here().to_string();
        match word.as_str()
        {
            "struct" | "union" => return self.group_type(word == "union"),
            "enum" => return self.enum_type(),
            "unsigned" | "signed" => {
                self.advance();
                return Ok(self.type_of_words(word == "signed"));
            }
            "long" | "short" if self.type_end_ahead(0) == Some(2) => return Ok(self.type_of_words(true)),
            _ => {}
        }
        let name = self.expect_name("a type")?;
        let base = match self.known_type(&word)
        {
            Some(base) => base,
            None => self.late_type(word),
        };
        return Ok(TypeUse { base, endian: None, arguments: Vec::new(), label: name, place });
    }

    /// `long long`, `short int`, or what stands behind `unsigned`.
    fn type_of_words(&mut self, is_signed: bool) -> TypeUse
    {
        let place = self.place();
        let mut bytes = 4;
        let mut words = Vec::new();
        for _ in 0..self.width_words_ahead(0)
        {
            let word = self.text_here().to_string();
            let known = known_types::of_templates(&word);
            let own = known.and_then(|base| return if let TypeBase::Plain(scalar) = base { u8::try_from(scalar.length()).ok() } else { None });
            let is_width = word != "int" || words.is_empty();
            if is_width
            {
                bytes = if word == "long" && words.last().is_some_and(|last: &String| return last == "long") { 8 } else { own.unwrap_or(bytes) };
            }
            words.push(word);
            self.advance();
        }
        let written = words.join(" ");
        let label = self.preparation.names.of(&if is_signed { written } else { format!("unsigned {written}") });
        return TypeUse { base: known_types::of_width(bytes, is_signed), endian: None, arguments: Vec::new(), label, place };
    }

    /// `int name(int a, ...) {`, or the same with a `;`, which only says that it will come.
    fn begins_function(&self, from: usize) -> bool
    {
        let is_named = matches!(self.ahead(from), Word::Name(_));
        let Some(length) = self.type_end_ahead(from).or_else(|| return is_named.then(|| return from.saturating_add(1))) else
        {
            return false;
        };
        let bracket = length.saturating_add(1);
        if !matches!(self.ahead(length), Word::Name(_)) || !self.is_mark_ahead(bracket, "(")
        {
            return false;
        }
        let mut open = 1_usize;
        let mut at = bracket;
        while open > 0
        {
            at = at.saturating_add(1);
            match self.ahead(at)
            {
                Word::Mark("(") => open = open.saturating_add(1),
                Word::Mark(")") => open = open.saturating_sub(1),
                Word::End | Word::Mark(";" | "{") => return false,
                _ => {}
            }
        }
        let after = at.saturating_add(1);
        if self.is_mark_ahead(after, "{")
        {
            return true;
        }
        // `Record first(5);` places something, `int size(int of);` only announces a function.
        let first = bracket.saturating_add(1);
        let takes_something = self.type_end_ahead(first).is_some_and(|length| return matches!(self.ahead(length), Word::Name(_) | Word::Mark("&" | ")")));
        // Only a structure can be given something where it is placed, so with any other type
        // it is a function, even when nobody has said yet what it takes.
        let gives_plain = if let Word::Name(name) = self.ahead(from) { known_types::of_templates(self.text_of(*name)).is_some() } else { false };
        let takes_constant = self.is_word_ahead(first, "const");
        return self.is_mark_ahead(after, ";") && (self.is_mark_ahead(first, ")") || takes_something || takes_constant || gives_plain);
    }

    fn template_function(&mut self) -> Result<(), Refusal>
    {
        let returns = self.template_type()?;
        let name = self.expect_name("the name of the function")?;
        let takes = self.template_parameters()?;
        if self.take_mark(";")
        {
            return Ok(());
        }
        let full = self.text_of(name).to_string();
        let number = self.functions.len();
        self.function_ids.insert(full, number);
        self.functions.push(Function { takes, returns: Some(returns), body: Vec::new() });
        let body = self.block_of(Context::Function)?;
        self.take_mark(";");
        if let Some(function) = self.functions.get_mut(number)
        {
            function.body = body;
        }
        return Ok(());
    }

    /// `(int a, string &b, uchar c[])`
    fn template_parameters(&mut self) -> Result<Vec<Parameter>, Refusal>
    {
        self.expect_mark("(")?;
        let mut takes = Vec::new();
        if self.is_word("void") && self.is_mark_ahead(1, ")")
        {
            self.advance();
        }
        while !self.take_mark(")")
        {
            while self.take_word("const") || self.take_word("local")
            {
                // A parameter is both anyway.
            }
            let type_use = self.template_type()?;
            let mut is_reference = self.take_mark("&");
            let name = self.expect_name("the name of a parameter")?;
            if self.take_mark("[")
            {
                if !self.is_mark("]")
                {
                    self.expression()?;
                }
                self.expect_mark("]")?;
                is_reference = true;
            }
            let default = if self.take_mark("=") { Some(self.value()?) } else { None };
            takes.push(Parameter { name, type_use, is_reference, is_rest: false, default });
            if !self.take_mark(",")
            {
                self.expect_mark(")")?;
                break;
            }
        }
        return Ok(takes);
    }

    /// `<format=hex, name="x", read=Read>`
    fn template_attributes(&mut self) -> Result<Vec<Attribute>, Refusal>
    {
        let mut attributes = Vec::new();
        if !self.take_mark("<")
        {
            return Ok(attributes);
        }
        while !self.take_closing_angle()
        {
            attributes.push(self.template_attribute()?);
            if !self.take_mark(",")
            {
                self.expect_closing_angle()?;
                break;
            }
        }
        return Ok(attributes);
    }

    fn template_attribute(&mut self) -> Result<Attribute, Refusal>
    {
        let place = self.place();
        let name = self.expect_name("the name of an attribute")?;
        // dispatch-table: allow: the names of a fixed vocabulary
        let kind = match self.text_of(name)
        {
            "read" => AttributeKind::Format,
            "format" => AttributeKind::Radix,
            "name" => AttributeKind::Name,
            "comment" => AttributeKind::Comment,
            "bgcolor" => AttributeKind::ColorOfTemplate,
            "hidden" => AttributeKind::Hidden,
            "size" => AttributeKind::Size,
            _ => AttributeKind::Other,
        };
        let mut arguments = Vec::new();
        if self.take_mark("=")
        {
            let is_bare = self.name_here().is_some() && (self.is_mark_ahead(1, ",") || self.is_mark_ahead(1, ">"));
            let is_word = matches!(self.text_here(), "true" | "false" | "TRUE" | "FALSE" | "this");
            let mut value = self.value_in_angles()?;
            let own = if let ExpressionKind::Name(own, _) = value.kind { Some(own) } else { None };
            if let (Some(own), true, true) = (own, is_bare && !is_word, kind != AttributeKind::Radix)
            {
                let callee = self.callee(self.text_of(own).to_string());
                value = Expression { kind: ExpressionKind::Function(callee, Some(own)), place: value.place };
            }
            arguments.push(value);
        }
        return Ok(Attribute { kind, name, arguments, place });
    }
}
