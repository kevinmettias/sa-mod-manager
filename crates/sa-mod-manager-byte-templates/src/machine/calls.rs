//! Calling functions, of the template and of its library.

use super::frames::{Frame, FrameKind, Hold, Variable};
use super::nodes::Nodes;
use super::types::Kind;
use super::values::Value;
use super::{Flow, Machine, Stop};
use crate::fault::Place;
use crate::syntax::{Callee, Expression, ExpressionKind, Parameter, Role, Scalar};
use std::rc::Rc;

impl<'t> Machine<'t>
{
    pub(super) fn call_with(&mut self, callee: usize, arguments: &'t [Expression], place: Place) -> Result<Value, Stop>
    {
        let program = self.program;
        let given = match program.callees.get(callee)
        {
            Some(Callee::Function(number)) => {
                let takes = program.functions.get(*number).map(|function| return function.takes.as_slice());
                self.hand_over(takes.unwrap_or_default(), arguments)?
            }
            Some(Callee::Writer(_)) => {
                let mut given = Vec::with_capacity(arguments.len());
                let mut kinds = Vec::with_capacity(arguments.len());
                for argument in arguments
                {
                    given.push(self.reference(argument)?);
                    kinds.push(self.kind_said_by(argument)?);
                }
                // Only now, as an argument can be such a function itself.
                self.script.kinds = kinds;
                given
            }
            _ => self.hand_over(&[], arguments)?,
        };
        self.place = place;
        return self.call(callee, given);
    }

    /// The type that stands before a value, as in `(ushort)5`.
    fn kind_said_by(&mut self, argument: &'t Expression) -> Result<Option<Scalar>, Stop>
    {
        let ExpressionKind::Cast(to, _) = &argument.kind else
        {
            return Ok(None);
        };
        let concrete = self.resolve(to)?;
        return Ok(match self.hold_of(&concrete)?
        {
            Hold::Plain(scalar) | Hold::Entry(_, scalar) => Some(scalar),
            _ => None,
        });
    }

    /// Works out what a function is given. What is taken by reference stays the variable it is.
    pub(super) fn hand_over(&mut self, takes: &'t [Parameter], arguments: &'t [Expression]) -> Result<Vec<Value>, Stop>
    {
        let mut given = Vec::with_capacity(arguments.len());
        for (index, argument) in arguments.iter().enumerate()
        {
            if takes.get(index).is_some_and(|parameter| return parameter.is_reference)
            {
                given.push(self.reference(argument)?);
                continue;
            }
            match self.evaluate(argument)?
            {
                // Everything a function was given beyond its names can be handed on.
                Value::Rest(rest) => given.extend(rest.iter().cloned()),
                value => given.push(value),
            }
        }
        return Ok(given);
    }

    /// Makes variables of what a function or a structure is given.
    pub(super) fn receive(&mut self, takes: &'t [Parameter], given: Vec<Value>) -> Result<(), Stop>
    {
        let mut given = given.into_iter();
        for parameter in takes
        {
            if parameter.is_rest
            {
                let rest: Vec<Value> = given.by_ref().collect();
                self.declare(parameter, Value::Rest(Rc::new(rest)), Hold::Anything);
                return Ok(());
            }
            let value = match (given.next(), &parameter.default)
            {
                (Some(value), _) => value,
                (None, Some(default)) => self.evaluate(default)?,
                (None, None) => return Err(self.fault(format!("`{}` has to be given here", self.program.names.text(parameter.name)))),
            };
            if parameter.is_reference
            {
                self.declare(parameter, value, Hold::Reference);
                continue;
            }
            let concrete = self.resolve(&parameter.type_use)?;
            let hold = self.hold_of(&concrete)?;
            // A field that is handed over stays the field, so that it can be asked where it is.
            let is_kept = matches!(concrete.kind, Kind::Auto | Kind::Group(..) | Kind::Bits(..) | Kind::Library(..)) && matches!(value, Value::Field(_));
            let value = if is_kept { value } else { self.held(value, &hold)? };
            self.declare(parameter, value, hold);
        }
        return Ok(());
    }

    fn declare(&mut self, parameter: &Parameter, value: Value, hold: Hold)
    {
        if let Some(frame) = self.frame()
        {
            frame.declare(parameter.name, Variable { value, hold, role: Role::Local });
        }
    }

    /// Calls whatever the name turned out to mean.
    pub(crate) fn call(&mut self, callee: usize, given: Vec<Value>) -> Result<Value, Stop>
    {
        let program = self.program;
        return match program.callees.get(callee)
        {
            Some(Callee::Function(number)) => self.call_function(*number, given),
            Some(Callee::Native(run) | Callee::Writer(run)) => run(self, &given),
            Some(Callee::Unknown(name)) => Err(self.fault(format!("there is no function `{name}`"))),
            None => Ok(Value::Nothing),
        };
    }

    pub(super) fn call_function(&mut self, number: usize, given: Vec<Value>) -> Result<Value, Stop>
    {
        let program = self.program;
        let Some(function) = program.functions.get(number) else
        {
            return Ok(Value::Nothing);
        };
        self.enter()?;
        self.frames.push(Frame::new(FrameKind::Function, Nodes::ROOT));
        self.receive(&function.takes, given)?;
        let flow = self.run_all(&function.body)?;
        let mut value = if let Flow::Return(value) = flow { value } else { Value::Nothing };
        // The variables of the function are gone when somebody looks at what it gives back.
        if let Value::Variable(..) = value
        {
            value = self.value_behind(&value);
        }
        if let (Some(returns), false) = (&function.returns, matches!(value, Value::Nothing))
        {
            let concrete = self.resolve(returns)?;
            if !matches!(concrete.kind, Kind::Nothing)
            {
                let hold = self.hold_of(&concrete)?;
                value = self.held(value, &hold)?;
            }
        }
        self.frames.pop();
        self.leave();
        return Ok(value);
    }
}
