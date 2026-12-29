//! What the operators make of two values. Numbers are counted in 128 bits and wrap around.

use super::values::Value;
use crate::syntax::{BinaryOperator, UnaryOperator};
use std::cmp::Ordering;
use std::rc::Rc;

/// Where a text ends that stands in more room than it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Texts
{
    /// At its first zero, as in C.
    ToZero,
    /// Before the zeros at its end.
    WithoutEnd,
}

impl Texts
{
    pub fn cut(self, text: &[u8]) -> &[u8]
    {
        let end = match self
        {
            Self::ToZero => text.iter().position(|byte| return *byte == 0),
            Self::WithoutEnd => Some(text.iter().rposition(|byte| return *byte != 0).map_or(0, |last| return last.saturating_add(1))),
        };
        return text.get(..end.unwrap_or(text.len())).unwrap_or(text);
    }
}

pub(crate) fn same_text(left: &[u8], right: &[u8], texts: Texts) -> bool
{
    return texts.cut(left) == texts.cut(right);
}

fn word(operator: BinaryOperator) -> &'static str
{
    return match operator
    {
        BinaryOperator::Add => "+",
        BinaryOperator::Subtract => "-",
        BinaryOperator::Multiply => "*",
        BinaryOperator::Divide => "/",
        BinaryOperator::Remainder => "%",
        BinaryOperator::ShiftLeft => "<<",
        BinaryOperator::ShiftRight => ">>",
        BinaryOperator::BitAnd => "&",
        BinaryOperator::BitOr => "|",
        BinaryOperator::BitXor => "^",
        BinaryOperator::And => "&&",
        BinaryOperator::Or => "||",
        BinaryOperator::Xor => "^^",
        BinaryOperator::Equal => "==",
        BinaryOperator::Unequal => "!=",
        BinaryOperator::Less => "<",
        BinaryOperator::LessOrEqual => "<=",
        BinaryOperator::Greater => ">",
        BinaryOperator::GreaterOrEqual => ">=",
    };
}

/// Whether what was compared is what the operator asks for. `None`: it compares nothing.
fn compared(operator: BinaryOperator, order: Option<Ordering>) -> Option<bool>
{
    return Some(match operator
    {
        BinaryOperator::Equal => order == Some(Ordering::Equal),
        BinaryOperator::Unequal => order != Some(Ordering::Equal),
        BinaryOperator::Less => order == Some(Ordering::Less),
        BinaryOperator::LessOrEqual => matches!(order, Some(Ordering::Less | Ordering::Equal)),
        BinaryOperator::Greater => order == Some(Ordering::Greater),
        BinaryOperator::GreaterOrEqual => matches!(order, Some(Ordering::Greater | Ordering::Equal)),
        _ => return None,
    });
}

/// # Errors
/// When the operator means nothing for such values.
pub(super) fn combine(operator: BinaryOperator, left: &Value, right: &Value, texts: Texts) -> Result<Value, String>
{
    match operator
    {
        BinaryOperator::And => return Ok(Value::Flag(left.is_true() && right.is_true())),
        BinaryOperator::Or => return Ok(Value::Flag(left.is_true() || right.is_true())),
        BinaryOperator::Xor => return Ok(Value::Flag(left.is_true() != right.is_true())),
        _ => {}
    }
    if matches!(left, Value::Text(_)) || matches!(right, Value::Text(_))
    {
        return combine_texts(operator, left, right, texts);
    }
    if let (Value::Row(left), Value::Row(right)) = (left, right)
    {
        let is_same = left.len() == right.len()
            && left.iter().zip(right.iter()).all(|(left, right)| return matches!(combine(BinaryOperator::Equal, left, right, texts), Ok(Value::Flag(true))));
        if let BinaryOperator::Equal | BinaryOperator::Unequal = operator
        {
            return Ok(Value::Flag(is_same == (operator == BinaryOperator::Equal)));
        }
    }
    let refused = || return Err(format!("`{}` means nothing between {} and {}", word(operator), left.kind_name(), right.kind_name()));
    if matches!(left, Value::Real(_)) || matches!(right, Value::Real(_))
    {
        let (Some(left), Some(right)) = (left.real(), right.real()) else
        {
            return refused();
        };
        return combine_reals(operator, left, right).map_or_else(refused, Ok);
    }
    let (Some(left), Some(right)) = (left.whole(), right.whole()) else
    {
        return refused();
    };
    return combine_wholes(operator, left, right);
}

fn combine_wholes(operator: BinaryOperator, left: i128, right: i128) -> Result<Value, String>
{
    if let Some(holds) = compared(operator, Some(left.cmp(&right)))
    {
        return Ok(Value::Flag(holds));
    }
    let distance = u32::try_from(right).unwrap_or(u32::MAX);
    return Ok(Value::Whole(match operator
    {
        BinaryOperator::Add => left.wrapping_add(right),
        BinaryOperator::Subtract => left.wrapping_sub(right),
        BinaryOperator::Multiply => left.wrapping_mul(right),
        BinaryOperator::Divide | BinaryOperator::Remainder if right == 0 => return Err(format!("{left} is divided by zero here")),
        // Only the lowest number there is divided by -1 goes beyond the highest.
        BinaryOperator::Divide => left.checked_div(right).unwrap_or(left),
        BinaryOperator::Remainder => left.checked_rem(right).unwrap_or_default(),
        BinaryOperator::ShiftLeft => left.checked_shl(distance).unwrap_or_default(),
        BinaryOperator::ShiftRight => left.checked_shr(distance).unwrap_or(if left < 0 { -1 } else { 0 }),
        BinaryOperator::BitAnd => left & right,
        BinaryOperator::BitOr => left | right,
        _ => left ^ right,
    }));
}

fn combine_reals(operator: BinaryOperator, left: f64, right: f64) -> Option<Value>
{
    if let Some(holds) = compared(operator, left.partial_cmp(&right))
    {
        return Some(Value::Flag(holds));
    }
    return Some(Value::Real(match operator
    {
        BinaryOperator::Add => left + right,
        BinaryOperator::Subtract => left - right,
        BinaryOperator::Multiply => left * right,
        BinaryOperator::Divide => left / right,
        BinaryOperator::Remainder => left % right,
        _ => return None,
    }));
}

fn combine_texts(operator: BinaryOperator, left: &Value, right: &Value, texts: Texts) -> Result<Value, String>
{
    let refused = || return format!("`{}` means nothing between {} and {}", word(operator), left.kind_name(), right.kind_name());
    if let (BinaryOperator::Multiply, Value::Text(text), Some(count)) = (operator, left, right.whole())
    {
        let count = usize::try_from(count).map_err(|_| return refused())?;
        if text.len().saturating_mul(count) > super::MOST_LENGTH
        {
            return Err("the text that this makes is too long".to_string());
        }
        return Ok(Value::Text(Rc::new(text.repeat(count))));
    }
    // Next to a text a number is the character with that number.
    let bytes = |value: &Value| {
        let of_number = || return value.whole().and_then(|number| return u8::try_from(number).ok()).map(|byte| return vec![byte]);
        return value.bytes().map(std::borrow::Cow::into_owned).or_else(of_number);
    };
    let (Some(left_bytes), Some(right_bytes)) = (bytes(left), bytes(right)) else
    {
        return Err(refused());
    };
    let (left_text, right_text) = (texts.cut(&left_bytes), texts.cut(&right_bytes));
    if operator == BinaryOperator::Add
    {
        // In a pattern the zeros of a text count when something is put behind them.
        let (left_text, right_text) = if texts == Texts::ToZero { (left_text, right_text) } else { (left_bytes.as_slice(), right_bytes.as_slice()) };
        if left_text.len().saturating_add(right_text.len()) > super::MOST_LENGTH
        {
            return Err("the text that this makes is too long".to_string());
        }
        return Ok(Value::Text(Rc::new([left_text, right_text].concat())));
    }
    return compared(operator, Some(left_text.cmp(right_text))).map(Value::Flag).ok_or_else(refused);
}

/// # Errors
/// When the operator means nothing for such a value.
pub(super) fn turn(operator: UnaryOperator, value: &Value) -> Result<Value, String>
{
    let refused = || return format!("this means nothing for {}", value.kind_name());
    if operator == UnaryOperator::Not
    {
        return Ok(Value::Flag(!value.is_true()));
    }
    if let Value::Real(number) = value
    {
        return match operator
        {
            UnaryOperator::Minus => Ok(Value::Real(-number)),
            UnaryOperator::Plus => Ok(Value::Real(*number)),
            _ => Err(refused()),
        };
    }
    let whole = value.whole().ok_or_else(refused)?;
    return match operator
    {
        UnaryOperator::Minus => Ok(Value::Whole(whole.wrapping_neg())),
        UnaryOperator::Flip => Ok(Value::Whole(!whole)),
        _ => Ok(Value::Whole(whole)),
    };
}
