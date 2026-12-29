//! What only the pattern language of `ImHex` says.

mod declarations;

use super::{Context, Parser, Use, known_types};
use crate::fault::{Place, Refusal};
use crate::preparation::is_of_common_library;
use crate::syntax::{
    ArraySize, Attribute, AttributeKind, EnumEntry, Expression, ExpressionKind, Function, Group, Parameter, Statement, TypeArgument, TypeKind,
    TypeParameter, TypeUse,
};
use crate::words::{Token, Word};
use sa_mod_manager_byte_editing::values::Endian;

impl Parser<'_>
{
    /// Everything up to the end of the file, or to the `}` that ends a namespace.
    pub(super) fn pattern_file(&mut self) -> Result<(), Refusal>
    {
        self.check_nesting()?;
        while !self.is_at_end() && !self.is_mark("}")
        {
            let is_named_next = matches!(self.ahead(1), Word::Name(_));
            match self.text_here()
            {
                "import" => self.import()?,
                "namespace" if is_named_next => self.namespace()?,
                "using" if is_named_next => self.using()?,
                "struct" | "union" if is_named_next => self.group()?,
                "enum" if is_named_next => self.enumeration()?,
                "bitfield" if is_named_next => self.bitfield()?,
                "fn" if is_named_next => self.function()?,
                "struct" | "union" | "enum" | "bitfield" if matches!(self.ahead(1), Word::Mark("{" | ":")) => {
                    self.advance();
                    return self.refuse("expected a name for the type here, but found `{`");
                }
                _ => {
                    let mut body = std::mem::take(&mut self.body);
                    let read = self.statement(&mut body);
                    self.body = body;
                    read?;
                }
            }
        }
        if self.space.is_empty() && !self.is_at_end()
        {
            return self.refuse("this `}` closes nothing");
        }
        return Ok(());
    }

    /// `import std.mem;`, `import a.b as c;`, or a path in quotes where it was an `#include`.
    fn import(&mut self) -> Result<(), Refusal>
    {
        let place = self.place();
        self.advance();
        if self.take_mark("*") && !self.take_word("from")
        {
            return self.refuse(format!("expected `from` here, but found {}", self.found()));
        }
        let mut names: Vec<String> = Vec::new();
        if let Word::Text(path) = self.word().clone()
        {
            self.advance();
            names.push(String::from_utf8_lossy(&path).trim_end_matches(".pat").to_string());
        }
        else
        {
            loop
            {
                let name = self.expect_name("the name of what is imported")?;
                names.push(self.text_of(name).to_string());
                if !self.take_mark(".")
                {
                    break;
                }
            }
        }
        if self.take_word("as")
        {
            let alias = self.expect_name("another name for it")?;
            self.aliases.insert(self.text_of(alias).to_string(), names.join("::"));
        }
        self.expect_mark(";")?;
        let path = names.join("/");
        let words = match self.preparation.file(&format!("{path}.pat"), place)?
        {
            Some(words) => Some(words),
            None => self.preparation.file(&format!("{path}.hexpat"), place)?,
        };
        return match words
        {
            Some(words) => self.imported(&path, words),
            None if is_of_common_library(&format!("{path}/")) => Ok(()),
            None => Err(Refusal::new(place, format!("the file `{path}.pat` that is imported here is not there"))),
        };
    }

    fn imported(&mut self, path: &str, words: Vec<Token>) -> Result<(), Refusal>
    {
        let around = std::mem::take(&mut self.space);
        let context = std::mem::replace(&mut self.context, Context::Top);
        let read = self.read(words);
        self.space = around;
        self.context = context;
        if read.is_err() && is_of_common_library(&format!("{path}/"))
        {
            // What the library offers is built in, so a file of it that asks too much is left out.
            self.parameters.clear();
            self.is_in_angles = false;
            self.is_half = false;
            return Ok(());
        }
        return read;
    }

    fn namespace(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        if self.is_word("auto") && matches!(self.ahead(1), Word::Name(_))
        {
            self.advance();
        }
        let Some((path, words)) = self.path_ahead() else
        {
            return self.refuse("expected the name of the namespace here");
        };
        self.skip(words);
        self.expect_mark("{")?;
        let inner = self.full_name(&path);
        let around = std::mem::replace(&mut self.space, inner);
        let read = self.pattern_file();
        self.space = around;
        read?;
        self.expect_mark("}")?;
        self.take_mark(";");
        return Ok(());
    }

    /// `using Name = Type;`, or only `using Name;` before it is declared.
    fn using(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        let name = self.expect_name("a name for the type")?;
        let text = self.text_of(name).to_string();
        let parameters = self.type_parameters()?;
        if self.take_mark(";")
        {
            self.announce(&text, true);
            return Ok(());
        }
        self.expect_mark("=")?;
        self.parameters.extend(parameters.iter().map(|parameter| return (parameter.name, parameter.is_value)));
        let to = self.pattern_type()?;
        self.parameters.clear();
        let size = self.array_size()?;
        let attributes = self.pattern_attributes()?;
        self.expect_mark(";")?;
        let id = self.announce(&text, true);
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.parameters = parameters;
            declaration.kind = TypeKind::Alias { to, size };
            declaration.attributes = attributes;
        }
        return Ok(());
    }

    /// `<T, auto N>`
    fn type_parameters(&mut self) -> Result<Vec<TypeParameter>, Refusal>
    {
        let mut parameters = Vec::new();
        if !self.take_mark("<")
        {
            return Ok(parameters);
        }
        while !self.take_closing_angle()
        {
            let is_value = self.take_word("auto");
            let name = self.expect_name("the name of a parameter")?;
            parameters.push(TypeParameter { name, is_value });
            if !self.take_mark(",")
            {
                self.expect_closing_angle()?;
                break;
            }
        }
        return Ok(parameters);
    }

    fn group(&mut self) -> Result<(), Refusal>
    {
        let is_union = self.is_word("union");
        self.advance();
        let name = self.expect_name("the name of the structure")?;
        let text = self.text_of(name).to_string();
        let parameters = self.type_parameters()?;
        let id = self.announce(&text, true);
        self.parameters = parameters.iter().map(|parameter| return (parameter.name, parameter.is_value)).collect();
        let mut parents = Vec::new();
        if self.take_mark(":")
        {
            parents.push(self.pattern_type()?);
            while self.take_mark(",")
            {
                parents.push(self.pattern_type()?);
            }
        }
        let body = self.block_of(Context::Group)?;
        let attributes = self.pattern_attributes()?;
        self.parameters.clear();
        self.expect_mark(";")?;
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.parameters = parameters;
            declaration.kind = TypeKind::Group(Group { is_union, parents, takes: Vec::new(), body });
            declaration.attributes = attributes;
        }
        return Ok(());
    }

    fn bitfield(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        let name = self.expect_name("the name of the bitfield")?;
        let text = self.text_of(name).to_string();
        let parameters = self.type_parameters()?;
        let id = self.announce(&text, true);
        self.parameters = parameters.iter().map(|parameter| return (parameter.name, parameter.is_value)).collect();
        let body = self.block_of(Context::Bits)?;
        let attributes = self.pattern_attributes()?;
        self.parameters.clear();
        self.expect_mark(";")?;
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.parameters = parameters;
            declaration.kind = TypeKind::Bits(body);
            declaration.attributes = attributes;
        }
        return Ok(());
    }

    fn enumeration(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        let name = self.expect_name("the name of the enumeration")?;
        let text = self.text_of(name).to_string();
        let parameters = self.type_parameters()?;
        self.parameters = parameters.iter().map(|parameter| return (parameter.name, parameter.is_value)).collect();
        self.expect_mark(":")?;
        let underlying = self.pattern_type()?;
        let id = self.announce(&text, true);
        self.expect_mark("{")?;
        let mut entries = Vec::new();
        while !self.take_mark("}")
        {
            let name = self.expect_name("the name of an entry")?;
            let from = if self.take_mark("=") { Some(self.value()?) } else { None };
            let to = if self.take_mark("...") { Some(self.value()?) } else { None };
            self.pattern_attributes()?;
            entries.push(EnumEntry { name, from, to });
            if !self.take_mark(",")
            {
                self.expect_mark("}")?;
                break;
            }
        }
        let attributes = self.pattern_attributes()?;
        self.parameters.clear();
        self.expect_mark(";")?;
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.parameters = parameters;
            declaration.kind = TypeKind::Enumeration { underlying, entries };
            declaration.attributes = attributes;
        }
        return Ok(());
    }

    /// `fn name(u32 a, ref auto b, str c = "x", auto ... rest) { ... };`
    fn function(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        let name = self.expect_name("the name of the function")?;
        self.expect_mark("(")?;
        let mut takes = Vec::new();
        while !self.take_mark(")")
        {
            let is_reference = self.take_word("ref");
            let type_use = self.pattern_type()?;
            let is_reference = self.take_mark("&") || is_reference;
            let is_rest = self.take_mark("...");
            let name = self.expect_name("the name of a parameter")?;
            let default = if self.take_mark("=") { Some(self.value()?) } else { None };
            takes.push(Parameter { name, type_use, is_reference, is_rest, default });
            if !self.take_mark(",")
            {
                self.expect_mark(")")?;
                break;
            }
        }
        let returns = if self.take_mark("->") { Some(self.pattern_type()?) } else { None };
        let full = self.full_name(self.text_of(name));
        self.function_ids.insert(full, self.functions.len());
        // Room for it, so that the functions read meanwhile do not take its number.
        let number = self.functions.len();
        self.functions.push(Function { takes, returns, body: Vec::new() });
        let body = self.block_of(Context::Function)?;
        self.take_mark(";");
        if let Some(function) = self.functions.get_mut(number)
        {
            function.body = body;
        }
        return Ok(());
    }

    /// `be a::Type<u32, 5>`
    pub(super) fn pattern_type(&mut self) -> Result<TypeUse, Refusal>
    {
        self.check_nesting()?;
        let place = self.place();
        let mut endian = None;
        loop
        {
            if self.take_word("be")
            {
                endian = Some(Endian::Big);
            }
            else if self.take_word("le")
            {
                endian = Some(Endian::Little);
            }
            else if !self.take_word("const")
            {
                break;
            }
        }
        let Some((path, words)) = self.path_ahead() else
        {
            return self.refuse(format!("expected a type here, but found {}", self.found()));
        };
        self.skip(words);
        let base = match self.known_type(&path)
        {
            Some(base) => base,
            None => self.late_type(path.clone()),
        };
        let label = self.preparation.names.of(&path);
        let mut arguments = Vec::new();
        if self.take_mark("<")
        {
            while !self.take_closing_angle()
            {
                arguments.push(self.type_argument()?);
                if !self.take_mark(",")
                {
                    self.expect_closing_angle()?;
                    break;
                }
            }
        }
        return Ok(TypeUse { base, endian, arguments, label, place });
    }

    /// A type, or a value: what is no type that is known by now is a value.
    fn type_argument(&mut self) -> Result<TypeArgument, Refusal>
    {
        let is_ordered = self.is_word("be") || self.is_word("le");
        let is_type = is_ordered
            || self.path_ahead().is_some_and(|(path, words)| {
                return !self.is_mark_ahead(words, "(") && (self.is_mark_ahead(words, "<") || self.known_type(&path).is_some());
            });
        if is_type
        {
            return Ok(TypeArgument::Type(self.pattern_type()?));
        }
        return Ok(TypeArgument::Value(self.value_in_angles()?));
    }

    fn array_size(&mut self) -> Result<Option<ArraySize>, Refusal>
    {
        if !self.is_mark("[") || self.is_mark_ahead(1, "[")
        {
            return Ok(None);
        }
        self.advance();
        if self.take_mark("]")
        {
            return Ok(Some(ArraySize::Open));
        }
        let size = if self.is_word("while") && self.is_mark_ahead(1, "(")
        {
            self.skip(2);
            let condition = self.expression()?;
            self.expect_mark(")")?;
            ArraySize::While(condition)
        }
        else
        {
            ArraySize::Count(self.expression()?)
        };
        self.expect_mark("]")?;
        return Ok(Some(size));
    }

    /// `[[name("x"), hidden]]`, as often as it stands there.
    fn pattern_attributes(&mut self) -> Result<Vec<Attribute>, Refusal>
    {
        let mut attributes = Vec::new();
        while self.is_mark("[") && self.is_mark_ahead(1, "[")
        {
            self.skip(2);
            while !self.is_mark("]")
            {
                attributes.push(self.pattern_attribute()?);
                if !self.take_mark(",")
                {
                    break;
                }
            }
            self.expect_mark("]")?;
            self.expect_mark("]")?;
        }
        return Ok(attributes);
    }

    fn pattern_attribute(&mut self) -> Result<Attribute, Refusal>
    {
        let place = self.place();
        let Some((path, words)) = self.path_ahead() else
        {
            return self.refuse(format!("expected the name of an attribute here, but found {}", self.found()));
        };
        self.skip(words);
        // dispatch-table: allow: the names of a fixed vocabulary
        let kind = match path.as_str()
        {
            "color" | "single_color" => AttributeKind::Color,
            "name" => AttributeKind::Name,
            "comment" => AttributeKind::Comment,
            "format" | "format_read" => AttributeKind::Format,
            "transform" => AttributeKind::Transform,
            "hidden" | "tree_hidden" => AttributeKind::Hidden,
            "inline" => AttributeKind::Inline,
            "export" => AttributeKind::Export,
            "fixed_size" => AttributeKind::Size,
            "no_unique_address" => AttributeKind::NoAddress,
            "bitfield_order" => AttributeKind::BitOrder,
            "pointer_base" => AttributeKind::PointerBase,
            _ => AttributeKind::Other,
        };
        let mut arguments = if self.is_mark("(") { self.arguments()? } else { Vec::new() };
        if matches!(kind, AttributeKind::Format | AttributeKind::Transform | AttributeKind::PointerBase)
        {
            arguments = arguments.into_iter().map(|argument| return self.named_function(argument)).collect();
        }
        let name = self.preparation.names.of(&path);
        return Ok(Attribute { kind, name, arguments, place });
    }

    /// A function that is given by its name, with or without quotes.
    fn named_function(&mut self, argument: Expression) -> Expression
    {
        let (path, name) = match &argument.kind
        {
            ExpressionKind::Text(text) => (String::from_utf8_lossy(text).into_owned(), None),
            ExpressionKind::Name(name, _) => (self.text_of(*name).to_string(), Some(*name)),
            ExpressionKind::Path(number) => match self.paths.get(*number)
            {
                Some(Use { name, .. }) => (name.clone(), None),
                None => return argument,
            },
            _ => return argument,
        };
        let callee = self.callee(path);
        return Expression { kind: ExpressionKind::Function(callee, name), place: argument.place };
    }

    /// The type of a field in a bitfield that only has a name and a width.
    fn bits_type(&mut self, is_signed: bool, place: Place) -> TypeUse
    {
        let label = self.preparation.names.of(if is_signed { "signed" } else { "bits" });
        return TypeUse { base: known_types::of_bits(is_signed), endian: None, arguments: Vec::new(), label, place };
    }

    pub(super) fn pattern_statement(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        self.pattern_declaration_or_values(into)?;
        return self.expect_mark(";");
    }
}
