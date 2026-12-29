//! The flow of control, which both languages have, and what they say each in their own way
//! where they do.

use super::{Context, Parser};
use crate::dialect::Dialect;
use crate::fault::{Place, Refusal};
use crate::syntax::{Expression, Fit, ForLoop, MatchArm, Statement, StatementKind, SwitchArm};

impl Parser<'_>
{
    /// Reads one statement. One that declares several things becomes several.
    pub(super) fn statement(&mut self, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        self.check_nesting()?;
        let place = self.place();
        if self.take_mark(";")
        {
            return Ok(());
        }
        if self.is_mark("{")
        {
            let body = self.block()?;
            into.push(Statement { kind: StatementKind::Block(body), place });
            return Ok(());
        }
        if let Some(kind) = self.flow_of_control()?
        {
            into.push(Statement { kind, place });
            return Ok(());
        }
        return match self.dialect()
        {
            Dialect::Pattern => self.pattern_statement(into),
            Dialect::Template | Dialect::Script => self.template_statement(into),
        };
    }

    /// `{ ... }`
    pub(super) fn block(&mut self) -> Result<Vec<Statement>, Refusal>
    {
        self.expect_mark("{")?;
        let mut body = Vec::new();
        while !self.take_mark("}")
        {
            if self.is_at_end()
            {
                return self.refuse("expected `}` here, but the template ends");
            }
            self.statement(&mut body)?;
        }
        return Ok(body);
    }

    /// A body in which other things are allowed than around it.
    pub(super) fn block_of(&mut self, context: Context) -> Result<Vec<Statement>, Refusal>
    {
        let around = std::mem::replace(&mut self.context, context);
        let body = self.block();
        self.context = around;
        return body;
    }

    /// A block, or the one statement that stands in its place.
    fn branch(&mut self) -> Result<Vec<Statement>, Refusal>
    {
        if self.is_mark("{")
        {
            return self.block();
        }
        let mut body = Vec::new();
        self.statement(&mut body)?;
        return Ok(body);
    }

    fn condition(&mut self) -> Result<Expression, Refusal>
    {
        self.expect_mark("(")?;
        let condition = self.expressions()?;
        self.expect_mark(")")?;
        return Ok(condition);
    }

    /// Reads a statement that begins with one of the words for it.
    fn flow_of_control(&mut self) -> Result<Option<StatementKind>, Refusal>
    {
        let is_template = self.dialect().is_of_editor();
        let is_bracket_next = self.is_mark_ahead(1, "(");
        let kind = match self.text_here()
        {
            "if" => {
                let mut arms = Vec::new();
                let otherwise = loop
                {
                    self.advance();
                    let condition = self.condition()?;
                    arms.push((condition, self.branch()?));
                    if !self.take_word("else")
                    {
                        break Vec::new();
                    }
                    if !self.is_word("if")
                    {
                        break self.branch()?;
                    }
                };
                StatementKind::If { arms, otherwise }
            }
            "while" => {
                self.advance();
                let condition = self.condition()?;
                StatementKind::While { condition, body: self.branch()? }
            }
            "do" if is_template => {
                self.advance();
                let body = self.branch()?;
                if !self.take_word("while")
                {
                    return self.refuse(format!("expected `while` after the body of `do`, but found {}", self.found()));
                }
                let condition = self.condition()?;
                self.take_mark(";");
                StatementKind::DoWhile { body, condition }
            }
            "for" if is_bracket_next => self.for_loop()?,
            "switch" if is_template => self.switch()?,
            "match" if !is_template && is_bracket_next => self.matching()?,
            "try" if self.is_mark_ahead(1, "{") => {
                self.advance();
                let body = self.block()?;
                let otherwise = if self.take_word("catch") { self.block()? } else { Vec::new() };
                StatementKind::Try { body, otherwise }
            }
            "return" => {
                self.advance();
                let value = if self.is_mark(";") { None } else { Some(self.expressions()?) };
                self.expect_mark(";")?;
                StatementKind::Return(value)
            }
            "break" => {
                self.advance();
                self.expect_mark(";")?;
                StatementKind::Break
            }
            "continue" => {
                self.advance();
                self.expect_mark(";")?;
                StatementKind::Continue
            }
            _ => return Ok(None),
        };
        return Ok(Some(kind));
    }

    /// `for (i = 0; i < 5; i++)`, or with commas as `ImHex` writes it.
    fn for_loop(&mut self) -> Result<StatementKind, Refusal>
    {
        self.skip(2);
        let mut before = Vec::new();
        if !self.is_mark(";") && !self.is_mark(",")
        {
            match self.dialect()
            {
                Dialect::Pattern => self.pattern_declaration_or_value(&mut before)?,
                Dialect::Template | Dialect::Script => self.template_declaration_or_values(&mut before)?,
            }
        }
        self.next_of_for()?;
        let condition = if self.is_mark(";") { None } else { Some(self.expression()?) };
        self.next_of_for()?;
        let mut step = Vec::new();
        while !self.take_mark(")")
        {
            step.push(self.expression()?);
            if !self.take_mark(",")
            {
                self.expect_mark(")")?;
                break;
            }
        }
        let body = self.branch()?;
        return Ok(StatementKind::For(Box::new(ForLoop { before, condition, step, body })));
    }

    fn next_of_for(&mut self) -> Result<(), Refusal>
    {
        if self.dialect() == Dialect::Pattern && self.take_mark(",")
        {
            return Ok(());
        }
        return self.expect_mark(";");
    }

    fn switch(&mut self) -> Result<StatementKind, Refusal>
    {
        self.advance();
        let of = self.condition()?;
        self.expect_mark("{")?;
        let mut arms: Vec<SwitchArm> = Vec::new();
        while !self.take_mark("}")
        {
            if self.take_word("case")
            {
                let value = Some(self.value()?);
                self.expect_mark(":")?;
                arms.push(SwitchArm { value, body: Vec::new() });
                continue;
            }
            if self.is_word("default") && self.is_mark_ahead(1, ":")
            {
                self.skip(2);
                arms.push(SwitchArm { value: None, body: Vec::new() });
                continue;
            }
            let mut body = Vec::new();
            if self.is_at_end() || arms.is_empty()
            {
                return self.refuse(format!("expected `case` or `default` here, but found {}", self.found()));
            }
            self.statement(&mut body)?;
            if let Some(arm) = arms.last_mut()
            {
                arm.body.append(&mut body);
            }
        }
        return Ok(StatementKind::Switch { of, arms });
    }

    /// `match (a, b) { (1, _): ...; (2 | 3, 4 ... 6): { ... } }`
    fn matching(&mut self) -> Result<StatementKind, Refusal>
    {
        self.advance();
        let of = self.arguments()?;
        self.expect_mark("{")?;
        let mut arms = Vec::new();
        while !self.take_mark("}")
        {
            self.expect_mark("(")?;
            let mut fits = Vec::new();
            while !self.take_mark(")")
            {
                fits.push(self.fits()?);
                if !self.take_mark(",")
                {
                    self.expect_mark(")")?;
                    break;
                }
            }
            if fits.len() != of.len()
            {
                return self.refuse(format!("{} values are matched here, but this has {}", of.len(), fits.len()));
            }
            self.expect_mark(":")?;
            arms.push(MatchArm { fits, body: self.branch()? });
        }
        return Ok(StatementKind::Match { of, arms });
    }

    /// `1 | 3 ... 5 | _`
    fn fits(&mut self) -> Result<Vec<Fit>, Refusal>
    {
        let mut fits = Vec::new();
        loop
        {
            fits.push(if self.take_word("_")
            {
                Fit::Anything
            }
            else
            {
                let least = self.matched_value()?;
                if self.take_mark("...") { Fit::Range(least, self.matched_value()?) } else { Fit::Value(least) }
            });
            if !self.take_mark("|") && !self.take_mark("||")
            {
                return Ok(fits);
            }
        }
    }

    /// An expression that stands alone, such as a call.
    pub(super) fn lone_value(&mut self, place: Place, into: &mut Vec<Statement>) -> Result<(), Refusal>
    {
        let value = self.expression()?;
        into.push(Statement { kind: StatementKind::Do(value), place });
        return Ok(());
    }
}
