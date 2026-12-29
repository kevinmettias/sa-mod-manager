//! Expressions, which both languages write as C does.

use super::{Parser, Use};
use crate::dialect::Dialect;
use crate::fault::{Place, Refusal};
use crate::syntax::{BinaryOperator, Expression, ExpressionKind, TypeBase, TypeUse, UnaryOperator};
use crate::words::Word;
use sa_mod_manager_byte_editing::values::Endian;
use std::sync::Arc;

/// Binds tighter than the `|` of the pattern language, which separates choices where values
/// are matched.
const ABOVE_BIT_OR: u8 = 7;
/// Binds tighter than the `<` of the templates.
const ABOVE_COMPARISON: u8 = 9;

/// How tightly an operator binds, and which one it is. In the pattern language `x & 1 == 0`
/// asks for the lowest bit, where C compares first.
fn binary(mark: &str, dialect: Dialect) -> Option<(u8, BinaryOperator)>
{
    let either = |pattern: u8, template: u8| return if dialect == Dialect::Pattern { pattern } else { template };
    return Some(match mark
    {
        "||" => (1, BinaryOperator::Or),
        "^^" => (2, BinaryOperator::Xor),
        "&&" => (3, BinaryOperator::And),
        "|" => (either(6, 4), BinaryOperator::BitOr),
        "^" => (either(ABOVE_BIT_OR, 5), BinaryOperator::BitXor),
        "&" => (either(8, 6), BinaryOperator::BitAnd),
        "==" => (either(4, 7), BinaryOperator::Equal),
        "!=" => (either(4, 7), BinaryOperator::Unequal),
        "<" => (either(5, 8), BinaryOperator::Less),
        "<=" => (either(5, 8), BinaryOperator::LessOrEqual),
        ">" => (either(5, 8), BinaryOperator::Greater),
        ">=" => (either(5, 8), BinaryOperator::GreaterOrEqual),
        "<<" => (9, BinaryOperator::ShiftLeft),
        ">>" => (9, BinaryOperator::ShiftRight),
        "+" => (10, BinaryOperator::Add),
        "-" => (10, BinaryOperator::Subtract),
        "*" => (11, BinaryOperator::Multiply),
        "/" => (11, BinaryOperator::Divide),
        "%" => (11, BinaryOperator::Remainder),
        _ => return None,
    });
}

/// The operator before the `=` of `+=` and its like.
fn before_equals(mark: &str, dialect: Dialect) -> Option<BinaryOperator>
{
    if matches!(mark, "==" | "!=" | "<=" | ">=")
    {
        return None;
    }
    return binary(mark.strip_suffix('=')?, dialect).map(|(_, operator)| return operator);
}

/// `target = value`. In the language of the 010 Editor `0 != x = f()` and `a ? x = 1 : y = 2` give the last
/// name before the `=` the value, and not the whole that stands there.
fn assigned(dialect: Dialect, place: Place, target: Expression, operator: Option<BinaryOperator>, value: Expression) -> Expression
{
    let is_loose = dialect.is_of_editor();
    return match target.kind
    {
        ExpressionKind::Binary(own, sides) if is_loose => {
            let (first, last) = *sides;
            let last = assigned(dialect, place, last, operator, value);
            made(target.place, ExpressionKind::Binary(own, Box::new((first, last))))
        }
        ExpressionKind::Choice(sides) if is_loose => {
            let (condition, then, last) = *sides;
            let last = assigned(dialect, place, last, operator, value);
            made(target.place, ExpressionKind::Choice(Box::new((condition, then, last))))
        }
        kind => made(place, ExpressionKind::Assign(operator, Box::new((made(target.place, kind), value)))),
    };
}

fn made(place: Place, kind: ExpressionKind) -> Expression
{
    return Expression { kind, place };
}

impl Parser<'_>
{
    /// Any expression, also one that gives something a new value.
    pub(super) fn expression(&mut self) -> Result<Expression, Refusal>
    {
        self.check_nesting()?;
        let target = self.value()?;
        let place = self.place();
        let Word::Mark(mark) = self.word() else
        {
            return Ok(target);
        };
        let operator = before_equals(mark, self.dialect());
        if self.is_in_angles || (operator.is_none() && *mark != "=")
        {
            return Ok(target);
        }
        self.advance();
        let value = self.expression()?;
        return Ok(assigned(self.dialect(), place, target, operator, value));
    }

    /// An expression that gives nothing a new value.
    pub(super) fn value(&mut self) -> Result<Expression, Refusal>
    {
        let condition = self.binary(1)?;
        let place = self.place();
        if !self.take_mark("?")
        {
            return Ok(condition);
        }
        let then = if self.dialect().is_of_editor() { self.expression()? } else { self.value()? };
        self.expect_mark(":")?;
        let otherwise = self.value()?;
        return Ok(made(place, ExpressionKind::Choice(Box::new((condition, then, otherwise)))));
    }

    /// A value that a `>` ends, unless it stands in brackets.
    pub(super) fn value_in_angles(&mut self) -> Result<Expression, Refusal>
    {
        let was_in_angles = std::mem::replace(&mut self.is_in_angles, true);
        let value = self.value();
        self.is_in_angles = was_in_angles;
        return value;
    }

    /// A value that a `|` ends.
    pub(super) fn matched_value(&mut self) -> Result<Expression, Refusal>
    {
        return self.binary(ABOVE_BIT_OR);
    }

    /// A width that a `<` ends, since the attributes begin there.
    pub(super) fn width_of_bits(&mut self) -> Result<Expression, Refusal>
    {
        return self.binary(ABOVE_COMPARISON);
    }

    fn binary(&mut self, least: u8) -> Result<Expression, Refusal>
    {
        let mut left = self.unary()?;
        loop
        {
            let place = self.place();
            let Word::Mark(mark) = self.word() else
            {
                return Ok(left);
            };
            let is_end = self.is_in_angles && mark.starts_with('>');
            let Some((strength, operator)) = binary(mark, self.dialect()).filter(|(strength, _)| return *strength >= least && !is_end) else
            {
                return Ok(left);
            };
            self.advance();
            let right = self.binary(strength.saturating_add(1))?;
            left = made(place, ExpressionKind::Binary(operator, Box::new((left, right))));
        }
    }

    fn unary(&mut self) -> Result<Expression, Refusal>
    {
        self.check_nesting()?;
        let place = self.place();
        let Word::Mark(mark) = self.word() else
        {
            return self.with_what_follows();
        };
        let mark = *mark;
        let operator = match mark
        {
            "-" => UnaryOperator::Minus,
            "+" => UnaryOperator::Plus,
            "!" => UnaryOperator::Not,
            "~" => UnaryOperator::Flip,
            "*" => UnaryOperator::Follow,
            "++" | "--" => {
                self.advance();
                let target = Box::new(self.unary()?);
                return Ok(made(place, ExpressionKind::Step { target, is_up: mark == "++", is_before: true }));
            }
            // What is given by reference is said where it is taken, so this only gets in the way.
            "&" => {
                self.advance();
                return self.unary();
            }
            "(" if self.dialect().is_of_editor() => {
                if let Some(cast) = self.cast_in_brackets(place)?
                {
                    return Ok(cast);
                }
                return self.with_what_follows();
            }
            _ => return self.with_what_follows(),
        };
        self.advance();
        let operand = Box::new(self.unary()?);
        return Ok(made(place, ExpressionKind::Unary(operator, operand)));
    }

    /// `(uint)x`, when it is a type that stands in the brackets.
    fn cast_in_brackets(&mut self, place: Place) -> Result<Option<Expression>, Refusal>
    {
        if self.type_end_ahead(1).is_none_or(|end| return !self.is_mark_ahead(end, ")"))
        {
            return Ok(None);
        }
        self.advance();
        let type_use = self.template_type()?;
        self.expect_mark(")")?;
        let operand = self.unary()?;
        return Ok(Some(made(place, ExpressionKind::Cast(Box::new(type_use), Box::new(operand)))));
    }

    /// A value with its members, indices and `++`.
    fn with_what_follows(&mut self) -> Result<Expression, Refusal>
    {
        let mut value = self.primary()?;
        loop
        {
            let place = self.place();
            let kind = match self.word()
            {
                Word::Mark("." | "->") => {
                    self.advance();
                    let member = self.expect_name("the name of a member")?;
                    match self.text_of(member)
                    {
                        "parent" if self.dialect() == Dialect::Pattern => ExpressionKind::ParentOf(Box::new(value)),
                        "this" => value.kind,
                        _ => ExpressionKind::Member(Box::new(value), member),
                    }
                }
                // `[[` begins the attributes of what stands before it.
                Word::Mark("[") if !(self.dialect() == Dialect::Pattern && self.is_mark_ahead(1, "[")) => {
                    self.advance();
                    let index = self.inside_brackets("]")?;
                    ExpressionKind::Index(Box::new(value), Box::new(index))
                }
                Word::Mark(mark @ ("++" | "--")) => {
                    let is_up = *mark == "++";
                    self.advance();
                    ExpressionKind::Step { target: Box::new(value), is_up, is_before: false }
                }
                _ => return Ok(value),
            };
            value = made(place, kind);
        }
    }

    /// One expression up to the bracket that closes it. A `>` in it is only a `>`.
    fn inside_brackets(&mut self, closing: &str) -> Result<Expression, Refusal>
    {
        let was_in_angles = std::mem::take(&mut self.is_in_angles);
        let value = self.expressions();
        self.is_in_angles = was_in_angles;
        let value = value?;
        self.expect_mark(closing)?;
        return Ok(value);
    }

    /// One expression, or in a template several with commas, of which the last one counts.
    pub(super) fn expressions(&mut self) -> Result<Expression, Refusal>
    {
        let place = self.place();
        let first = self.expression()?;
        if self.dialect() == Dialect::Pattern || !self.is_mark(",")
        {
            return Ok(first);
        }
        let mut parts = vec![first];
        while self.take_mark(",")
        {
            parts.push(self.expression()?);
        }
        return Ok(made(place, ExpressionKind::Sequence(parts)));
    }

    /// `(a, b, c)`
    pub(super) fn arguments(&mut self) -> Result<Vec<Expression>, Refusal>
    {
        self.expect_mark("(")?;
        return self.list_until(")");
    }

    fn list_until(&mut self, closing: &str) -> Result<Vec<Expression>, Refusal>
    {
        let was_in_angles = std::mem::take(&mut self.is_in_angles);
        let mut list = Vec::new();
        while !self.take_mark(closing)
        {
            list.push(self.expression()?);
            if !self.take_mark(",")
            {
                self.expect_mark(closing)?;
                break;
            }
        }
        self.is_in_angles = was_in_angles;
        return Ok(list);
    }

    fn primary(&mut self) -> Result<Expression, Refusal>
    {
        let place = self.place();
        let kind = match self.word().clone()
        {
            Word::Whole(number) => ExpressionKind::Whole(number),
            Word::Real(number) => ExpressionKind::Real(number),
            Word::Character(code) => ExpressionKind::Character(code),
            Word::Text(text) => return Ok(made(place, self.texts(text))),
            Word::Mark("(") => {
                self.advance();
                return self.inside_brackets(")");
            }
            Word::Mark("{") => {
                self.advance();
                return Ok(made(place, ExpressionKind::List(self.list_until("}")?)));
            }
            Word::Mark("$") => {
                self.advance();
                if self.is_mark("[") && !self.is_mark_ahead(1, "[")
                {
                    self.advance();
                    return Ok(made(place, ExpressionKind::ByteAt(Box::new(self.inside_brackets("]")?))));
                }
                return Ok(made(place, ExpressionKind::Here));
            }
            Word::Name(_) => return self.named(place),
            _ => return self.refuse(format!("expected a value here, but found {}", self.found())),
        };
        self.advance();
        return Ok(made(place, kind));
    }

    /// Texts that stand next to each other are one.
    fn texts(&mut self, first: Arc<[u8]>) -> ExpressionKind
    {
        self.advance();
        let mut whole = first;
        while let Word::Text(next) = self.word()
        {
            whole = Arc::from([&*whole, &**next].concat());
            self.advance();
        }
        return ExpressionKind::Text(whole);
    }

    /// What begins with a name: a variable, a call, a cast or one of the words of the language.
    fn named(&mut self, place: Place) -> Result<Expression, Refusal>
    {
        let is_called = self.is_mark_ahead(1, "(");
        let is_pattern = self.dialect() == Dialect::Pattern;
        let word = self.text_here().to_string();
        let is_entry = self.name_here().is_some_and(|name| return self.entries.contains_key(&name));
        let kind = match word.as_str()
        {
            // An enumeration may have an entry of that name.
            "TRUE" | "FALSE" if is_entry => return self.path_or_call(place),
            "true" | "TRUE" => ExpressionKind::Flag(true),
            "false" | "FALSE" => ExpressionKind::Flag(false),
            "this" => ExpressionKind::This,
            "parent" if is_pattern => ExpressionKind::Parent,
            "sizeof" | "addressof" | "typenameof" | "startof" | "parentof" | "exists" | "function_exists" if is_called => {
                self.skip(2);
                let was_in_angles = std::mem::take(&mut self.is_in_angles);
                let asked = self.asked_about(&word);
                self.is_in_angles = was_in_angles;
                let kind = asked?;
                self.expect_mark(")")?;
                return Ok(made(place, kind));
            }
            "be" | "le" if is_pattern => {
                let type_use = self.pattern_type()?;
                return self.cast(place, type_use);
            }
            _ => return self.path_or_call(place),
        };
        self.advance();
        return Ok(made(place, kind));
    }

    /// `u32(x)`
    fn cast(&mut self, place: Place, type_use: TypeUse) -> Result<Expression, Refusal>
    {
        self.expect_mark("(")?;
        let operand = self.inside_brackets(")")?;
        return Ok(made(place, ExpressionKind::Cast(Box::new(type_use), Box::new(operand))));
    }

    /// What stands in the brackets of `sizeof(...)` and its like.
    fn asked_about(&mut self, word: &str) -> Result<ExpressionKind, Refusal>
    {
        if word == "function_exists"
        {
            let (path, words) = self.path_ahead().unwrap_or_default();
            self.skip(words);
            return Ok(ExpressionKind::FunctionExists(self.callee(path)));
        }
        if matches!(word, "sizeof" | "typenameof")
        {
            if let Some(type_use) = self.type_before_bracket()?
            {
                let type_use = Box::new(type_use);
                return Ok(if word == "sizeof" { ExpressionKind::SizeOfType(type_use) } else { ExpressionKind::NameOfType(type_use) });
            }
        }
        let asked = Box::new(self.expression()?);
        return Ok(match word
        {
            "sizeof" => ExpressionKind::SizeOf(asked),
            "typenameof" => ExpressionKind::NameOfTypeOf(asked),
            "parentof" => ExpressionKind::ParentOf(asked),
            "exists" => ExpressionKind::Exists(asked),
            _ => ExpressionKind::AddressOf(asked),
        });
    }

    /// The type that stands here, when it is one and nothing else is in the brackets.
    fn type_before_bracket(&mut self) -> Result<Option<TypeUse>, Refusal>
    {
        if self.dialect().is_of_editor()
        {
            let is_type = self.type_end_ahead(0).is_some_and(|end| return self.is_mark_ahead(end, ")"));
            return if is_type { self.template_type().map(Some) } else { Ok(None) };
        }
        let is_ordered = self.is_word("be") || self.is_word("le");
        let is_type = is_ordered || self.path_ahead().is_some_and(|(path, _)| return self.known_type(&path).is_some());
        return if is_type { self.pattern_type().map(Some) } else { Ok(None) };
    }

    fn path_or_call(&mut self, place: Place) -> Result<Expression, Refusal>
    {
        let name = self.name_here();
        let Some((path, words)) = self.path_ahead() else
        {
            return self.refuse("expected a name here");
        };
        if self.is_mark_ahead(words, "(")
        {
            if self.dialect() == Dialect::Pattern
            {
                if let Some(base @ (TypeBase::Plain(_) | TypeBase::Str | TypeBase::Declared(_) | TypeBase::Parameter(_))) = self.known_type(&path)
                {
                    self.skip(words);
                    let label = self.preparation.names.of(&path);
                    return self.cast(place, TypeUse { base, endian: None::<Endian>, arguments: Vec::new(), label, place });
                }
            }
            self.skip(words);
            let callee = self.callee(path);
            let arguments = self.arguments()?;
            return Ok(made(place, ExpressionKind::Call(callee, arguments)));
        }
        self.skip(words);
        if words > 1
        {
            self.paths.push(Use { space: self.space.clone(), name: path });
            return Ok(made(place, ExpressionKind::Path(self.paths.len().saturating_sub(1))));
        }
        let Some(name) = name else
        {
            return self.refuse("expected a name here");
        };
        return Ok(made(place, ExpressionKind::Name(name, self.name_in_space(&path))));
    }

    /// How a variable is called from outside, when the namespace of now or one around it has it.
    fn name_in_space(&mut self, name: &str) -> Option<crate::names::Name>
    {
        if self.space.is_empty()
        {
            return None;
        }
        let full = super::linking::seen_from(&self.space, name).find(|full| return self.variables.contains(full))?;
        return Some(self.preparation.names.of(&full));
    }
}
