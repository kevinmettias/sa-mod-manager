//! What a function was given, as what it needs.

use crate::machine::{Machine, Stop, Texts, Value, encode};
use crate::syntax::Scalar;

impl Machine<'_>
{
    /// The value at `index`, without the field or variable it came from.
    pub(super) fn given(&mut self, given: &[Value], index: usize) -> Result<Value, Stop>
    {
        let Some(value) = given.get(index) else
        {
            return Err(self.fault(format!("this function needs at least {} values", index.saturating_add(1))));
        };
        return self.plain(value.clone());
    }

    pub(super) fn given_whole(&mut self, given: &[Value], index: usize) -> Result<i128, Stop>
    {
        let value = self.given(given, index)?;
        return value.whole().ok_or_else(|| return self.fault(format!("value {} has to be a number, but is {}", index.saturating_add(1), value.kind_name())));
    }

    /// The number at `index`, or `otherwise` when nothing stands there.
    pub(super) fn given_whole_or(&mut self, given: &[Value], index: usize, otherwise: i128) -> Result<i128, Stop>
    {
        return if given.len() > index { self.given_whole(given, index) } else { Ok(otherwise) };
    }

    pub(super) fn given_real(&mut self, given: &[Value], index: usize) -> Result<f64, Stop>
    {
        let value = self.given(given, index)?;
        return value.real().ok_or_else(|| return self.fault(format!("value {} has to be a number, but is {}", index.saturating_add(1), value.kind_name())));
    }

    /// The text at `index`, without zeros behind its end.
    pub(super) fn given_text(&mut self, given: &[Value], index: usize) -> Result<Vec<u8>, Stop>
    {
        let value = self.given(given, index)?;
        let texts = if self.is_template() { Texts::ToZero } else { Texts::WithoutEnd };
        return Ok(match &value
        {
            Value::Text(text) => texts.cut(text).to_vec(),
            other => self.shown_plainly(other).into_bytes(),
        });
    }

    /// What kind of number stands at `index`, for the functions that are handed variables: that of the
    /// variable, or the one that the template says there.
    pub(super) fn given_scalar(&self, given: &[Value], index: usize) -> Option<Scalar>
    {
        let said = self.script.kinds.get(index).copied().flatten();
        return said.or_else(|| return given.get(index).and_then(|value| return self.scalar_of_value(value)));
    }

    /// The value at `index` as bytes. A text has no zero at its end, and a number as many as its type, or four.
    pub(super) fn given_bytes(&mut self, given: &[Value], index: usize) -> Result<Vec<u8>, Stop>
    {
        return match self.given(given, index)?
        {
            Value::Text(_) => self.given_text(given, index),
            value => Ok(encode(&value, self.given_scalar(given, index).unwrap_or(Scalar::unsigned(4)), self.endian)),
        };
    }

    /// The place in the file whose address stands at `index`, or the place of now.
    pub(super) fn given_place(&mut self, given: &[Value], index: usize) -> Result<u64, Stop>
    {
        if given.len() <= index
        {
            return Ok(self.here());
        }
        let address = self.given_whole(given, index)?;
        return self.place_at(address);
    }

    /// Gives a variable that a function was handed a value. Whatever else it was handed
    /// cannot keep one.
    pub(super) fn store_given(&mut self, into: &Value, value: Value) -> Result<(), Stop>
    {
        return if matches!(into, Value::Variable(..) | Value::Field(_)) { self.store_behind(into, value) } else { Ok(()) };
    }

    pub(super) fn made_text(&mut self, text: Vec<u8>) -> Result<Value, Stop>
    {
        self.pay_for(text.len())?;
        return Ok(Value::Text(std::rc::Rc::new(text)));
    }

    pub(super) fn made(&mut self, text: impl AsRef<[u8]>) -> Result<Value, Stop>
    {
        self.pay_for(text.as_ref().len())?;
        return Ok(Value::text(text));
    }
}

/// Does nothing, for what only means something in the window of another program.
pub(super) fn nothing(_machine: &mut Machine<'_>, _given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Whole(0));
}
