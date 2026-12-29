//! Running statements one after the other.

use super::frames::FrameKind;
use super::operators::{Texts, combine};
use super::values::Value;
use super::{Flow, Machine, Stop};
use crate::syntax::{BinaryOperator, Expression, Fit, ForLoop, MatchArm, Statement, StatementKind, SwitchArm};

impl<'t> Machine<'t>
{
    pub(super) fn run_all(&mut self, body: &'t [Statement]) -> Result<Flow, Stop>
    {
        for statement in body
        {
            match self.run_one(statement)?
            {
                Flow::Next => {}
                flow => return Ok(flow),
            }
        }
        return Ok(Flow::Next);
    }

    fn run_one(&mut self, statement: &'t Statement) -> Result<Flow, Stop>
    {
        self.step(statement.place)?;
        return match &statement.kind
        {
            StatementKind::Declare(declaration) => self.declare_or_place(declaration),
            StatementKind::Do(expression) => self.evaluate(expression).map(|_| return Flow::Next),
            StatementKind::If { arms, otherwise } => {
                let mut body = otherwise;
                for (condition, then) in arms
                {
                    if self.is_true(condition)?
                    {
                        body = then;
                        break;
                    }
                }
                self.in_block(|machine| return machine.run_all(body))
            }
            StatementKind::Return(value) => {
                let value = match value
                {
                    Some(value) => self.evaluate(value)?,
                    None => Value::Nothing,
                };
                // Outside of a function it means that the template is done. A structure of the
                // 010 Editor only ends itself.
                let is_function = self.frames.last().is_some_and(|frame| return frame.kind == FrameKind::Function);
                if self.frames.len() == 1 || (!self.is_template() && !is_function)
                {
                    return Err(Stop::Done);
                }
                Ok(Flow::Return(value))
            }
            StatementKind::Break => Ok(Flow::Break),
            StatementKind::Continue => Ok(Flow::Continue),
            _ => self.run_rare(&statement.kind),
        };
    }

    #[inline(never)]
    fn run_rare(&mut self, kind: &'t StatementKind) -> Result<Flow, Stop>
    {
        return match kind
        {
            StatementKind::While { condition, body } => self.in_block(|machine| return machine.repeat(Some(condition), &[], body, false)),
            StatementKind::DoWhile { body, condition } => self.in_block(|machine| return machine.repeat(Some(condition), &[], body, true)),
            StatementKind::For(run) => self.in_block(|machine| return machine.run_for(run)),
            StatementKind::Switch { of, arms } => {
                let value = self.plain_of(of)?;
                self.in_block(|machine| return machine.run_switch(&value, arms))
            }
            StatementKind::Match { of, arms } => self.run_match(of, arms),
            StatementKind::Block(body) => self.in_block(|machine| return machine.run_all(body)),
            StatementKind::Try { body, otherwise } => {
                let owner = self.owner();
                let count = self.nodes.get(owner).children.len();
                if let Ok(flow) = self.attempt(|machine| return machine.in_block(|machine| return machine.run_all(body)))?
                {
                    return Ok(flow);
                }
                // Nothing stays of what was tried in vain.
                self.nodes.drop_children_from(owner, count);
                self.in_block(|machine| return machine.run_all(otherwise))
            }
            _ => Ok(Flow::Next),
        };
    }

    /// The variables of a block cover those around it with the same name until it ends.
    fn in_block(&mut self, run: impl FnOnce(&mut Self) -> Result<Flow, Stop>) -> Result<Flow, Stop>
    {
        let around = self.frame().map_or(0, super::Frame::begin_block);
        let flow = run(self);
        if let Some(frame) = self.frame()
        {
            frame.end_block(around);
        }
        return flow;
    }

    fn run_for(&mut self, run: &'t ForLoop) -> Result<Flow, Stop>
    {
        self.run_all(&run.before)?;
        return self.repeat(run.condition.as_ref(), &run.step, &run.body, false);
    }

    fn repeat(&mut self, condition: Option<&'t Expression>, step: &'t [Expression], body: &'t [Statement], runs_first: bool) -> Result<Flow, Stop>
    {
        let mut is_first = runs_first;
        loop
        {
            self.take_steps(1)?;
            if !std::mem::take(&mut is_first)
            {
                if let Some(condition) = condition
                {
                    if !self.is_true(condition)?
                    {
                        return Ok(Flow::Next);
                    }
                }
            }
            match self.run_all(body)?
            {
                Flow::Break => return Ok(Flow::Next),
                Flow::Return(value) => return Ok(Flow::Return(value)),
                Flow::Next | Flow::Continue => {}
            }
            for expression in step
            {
                self.evaluate(expression)?;
            }
        }
    }

    fn is_equal(&self, left: &Value, right: &Value) -> bool
    {
        let texts = if self.is_template() { Texts::ToZero } else { Texts::WithoutEnd };
        return matches!(combine(BinaryOperator::Equal, left, right, texts), Ok(Value::Flag(true)));
    }

    /// Goes on from the arm that fits through those behind it, until there is a `break`.
    fn run_switch(&mut self, value: &Value, arms: &'t [SwitchArm]) -> Result<Flow, Stop>
    {
        let mut from = None;
        for (index, arm) in arms.iter().enumerate()
        {
            let Some(wanted) = &arm.value else
            {
                continue;
            };
            let wanted = self.plain_of(wanted)?;
            if self.is_equal(value, &wanted)
            {
                from = Some(index);
                break;
            }
        }
        let from = from.or_else(|| return arms.iter().position(|arm| return arm.value.is_none()));
        for arm in arms.iter().skip(from.unwrap_or(arms.len()))
        {
            match self.run_all(&arm.body)?
            {
                Flow::Next => {}
                Flow::Break => return Ok(Flow::Next),
                flow => return Ok(flow),
            }
        }
        return Ok(Flow::Next);
    }

    fn run_match(&mut self, of: &'t [Expression], arms: &'t [MatchArm]) -> Result<Flow, Stop>
    {
        let mut values = Vec::with_capacity(of.len());
        for expression in of
        {
            values.push(self.plain_of(expression)?);
        }
        for arm in arms
        {
            let mut fits = true;
            for (value, choices) in values.iter().zip(&arm.fits)
            {
                fits = fits && self.fits(value, choices)?;
            }
            if fits
            {
                return self.in_block(|machine| return machine.run_all(&arm.body));
            }
        }
        return Ok(Flow::Next);
    }

    fn fits(&mut self, value: &Value, choices: &'t [Fit]) -> Result<bool, Stop>
    {
        for choice in choices
        {
            let fits = match choice
            {
                Fit::Anything => true,
                Fit::Value(wanted) => {
                    let wanted = self.plain_of(wanted)?;
                    self.is_equal(value, &wanted)
                }
                Fit::Range(least, most) => {
                    let [least, most] = [self.whole(least)?, self.whole(most)?];
                    value.whole().is_some_and(|whole| return (least..=most).contains(&whole))
                }
            };
            if fits
            {
                return Ok(true);
            }
        }
        return Ok(false);
    }
}
