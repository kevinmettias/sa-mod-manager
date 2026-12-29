//! Numbers, in either language.

use super::Table;
use crate::machine::{Machine, Stop, Value};

pub(super) const PATTERNS: Table = &[
    ("std::math::min", min),
    ("std::math::max", max),
    ("std::math::clamp", clamp),
    ("std::math::abs", abs),
    ("std::math::sign", sign),
    ("std::math::floor", floor),
    ("std::math::ceil", ceil),
    ("std::math::round", round),
    ("std::math::trunc", trunc),
    ("std::math::pow", pow),
    ("std::math::sqrt", sqrt),
    ("std::math::cbrt", cbrt),
    ("std::math::exp", exp),
    ("std::math::exp2", exp2),
    ("std::math::ln", ln),
    ("std::math::log2", log2),
    ("std::math::log10", log10),
    ("std::math::fmod", fmod),
    ("std::math::sin", sin),
    ("std::math::cos", cos),
    ("std::math::tan", tan),
    ("std::math::asin", asin),
    ("std::math::acos", acos),
    ("std::math::atan", atan),
    ("std::math::atan2", atan2),
    ("std::math::sinh", sinh),
    ("std::math::cosh", cosh),
    ("std::math::tanh", tanh),
    ("std::bit::popcount", popcount),
];

pub(super) const TEMPLATES: Table = &[
    ("Min", min),
    ("Max", max),
    ("Abs", abs),
    ("Floor", floor),
    ("Ceil", ceil),
    ("Round", round),
    ("Pow", pow),
    ("Sqrt", sqrt),
    ("Exp", exp),
    ("Log", ln),
    ("Log10", log10),
    ("Sin", sin),
    ("Cos", cos),
    ("Tan", tan),
    ("Asin", asin),
    ("Acos", acos),
    ("Atan", atan),
    ("Atan2", atan2),
];

/// Of all the values the one that `is_better` than the others.
fn best(machine: &mut Machine<'_>, given: &[Value], is_better: fn(f64, f64) -> bool) -> Result<Value, Stop>
{
    let mut best = machine.given(given, 0)?;
    machine.given_real(given, 0)?;
    for index in 1..given.len()
    {
        let own = machine.given_real(given, index)?;
        if best.real().is_some_and(|best| return is_better(own, best))
        {
            best = machine.given(given, index)?;
        }
    }
    return Ok(best);
}

fn min(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return best(machine, given, |own, best| return own < best);
}

fn max(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return best(machine, given, |own, best| return own > best);
}

fn clamp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [value, least, most] = [machine.given_real(given, 0)?, machine.given_real(given, 1)?, machine.given_real(given, 2)?];
    return machine.given(given, if value < least { 1 } else if value > most { 2 } else { 0 });
}

fn abs(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return Ok(match machine.given(given, 0)?
    {
        Value::Real(number) => Value::Real(number.abs()),
        _ => Value::Whole(machine.given_whole(given, 0)?.saturating_abs()),
    });
}

fn sign(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let number = machine.given_real(given, 0)?;
    return Ok(Value::Whole(if number > 0.0 { 1 } else { i128::from(number < 0.0).saturating_neg() }));
}

/// A whole number stays one where a function only takes the fraction away.
fn cut(machine: &mut Machine<'_>, given: &[Value], act: fn(f64) -> f64) -> Result<Value, Stop>
{
    return Ok(match machine.given(given, 0)?
    {
        Value::Real(number) => Value::Real(act(number)),
        _ => Value::Whole(machine.given_whole(given, 0)?),
    });
}

fn of_one(machine: &mut Machine<'_>, given: &[Value], act: fn(f64) -> f64) -> Result<Value, Stop>
{
    return Ok(Value::Real(act(machine.given_real(given, 0)?)));
}

fn of_two(machine: &mut Machine<'_>, given: &[Value], act: fn(f64, f64) -> f64) -> Result<Value, Stop>
{
    return Ok(Value::Real(act(machine.given_real(given, 0)?, machine.given_real(given, 1)?)));
}

fn floor(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return cut(machine, given, f64::floor);
}

fn ceil(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return cut(machine, given, f64::ceil);
}

fn round(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return cut(machine, given, f64::round);
}

fn trunc(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return cut(machine, given, f64::trunc);
}

/// Whole as long as both numbers are and the result fits.
fn pow(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    let [base, exponent] = [machine.given(given, 0)?, machine.given(given, 1)?];
    if let (Value::Whole(base), Value::Whole(exponent)) = (&base, &exponent)
    {
        if let Some(power) = u32::try_from(*exponent).ok().and_then(|exponent| return base.checked_pow(exponent))
        {
            return Ok(Value::Whole(power));
        }
    }
    return of_two(machine, given, f64::powf);
}

fn sqrt(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::sqrt);
}

fn cbrt(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::cbrt);
}

fn exp(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::exp);
}

fn exp2(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::exp2);
}

fn ln(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::ln);
}

fn log2(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::log2);
}

fn log10(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::log10);
}

fn fmod(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_two(machine, given, |left, right| return left % right);
}

fn sin(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::sin);
}

fn cos(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::cos);
}

fn tan(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::tan);
}

fn atan2(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_two(machine, given, f64::atan2);
}

fn popcount(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return Ok(Value::Whole(i128::from(machine.given_whole(given, 0)?.count_ones())));
}

fn asin(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::asin);
}

fn acos(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::acos);
}

fn atan(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::atan);
}

fn sinh(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::sinh);
}

fn cosh(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::cosh);
}

fn tanh(machine: &mut Machine<'_>, given: &[Value]) -> Result<Value, Stop>
{
    return of_one(machine, given, f64::tanh);
}
