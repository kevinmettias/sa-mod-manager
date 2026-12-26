//! The mission script, read by its commands and never by a fixed offset.
//!
//! A command is found by its opcode and the types of its arguments, wherever it
//! stands: a script that a mod moved or lengthened still answers. Each named
//! script (`SCRIPT_NAME`) runs to the next name, and a question is asked of one
//! named script only.

use Kind::{Float, Global, Integer, Label, Local, Number, Variable};
use std::collections::BTreeMap;
use std::ops::Range;

/// What an argument of a command has to be.
#[derive(Clone, Copy)]
pub(super) enum Kind
{
    Integer,
    Float,
    /// A number, or the global or array of globals that holds it.
    Number,
    Global,
    Local,
    Variable,
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Argument
{
    Integer(i32),
    Float(f64),
    Global(u16),
    /// An element of an array of globals, chosen by another variable.
    GlobalArray { first: u16, size: u8 },
    Local(u16),
    Label(String),
}

pub(super) struct Command
{
    opcode: u16,
    arguments: &'static [Kind],
}

const fn command(opcode: u16, arguments: &'static [Kind]) -> Command
{
    return Command { opcode, arguments };
}

/// Names the script that starts here.
const SCRIPT_NAME: Command = command(0x03A4, &[Label]);
const SET_GLOBAL_FLOAT: Command = command(0x0005, &[Global, Float]);
pub(super) const SET_LOCAL_INTEGER: Command = command(0x0006, &[Local, Integer]);
pub(super) const SET_LOCAL_FLOAT: Command = command(0x0007, &[Local, Float]);
pub(super) const IS_GLOBAL_EQUAL: Command = command(0x0038, &[Global, Integer]);
/// Sets a global to a constant the script's authors gave a name.
pub(super) const SET_GLOBAL_CONSTANT: Command = command(0x04AE, &[Global, Integer]);
/// A title in large letters, by its text key: text, time, style.
pub(super) const SHOW_TITLE: Command = command(0x00BA, &[Label, Integer, Integer]);
/// The character, then the model of the vehicle it is in.
pub(super) const IS_IN_VEHICLE: Command = command(0x00DD, &[Global, Integer]);
/// Whether a character is near a point: the point, the reach on each axis, and
/// whether the game draws the start marker there.
pub(super) const IS_NEAR: Command = command(0x00FE, NEAR);
pub(super) const IS_NEAR_ON_FOOT: Command = command(0x00FF, NEAR);
const NEAR: &[Kind] = &[Global, Number, Number, Number, Float, Float, Float, Integer];
/// Model, place, and the variable that keeps the object.
pub(super) const CREATE_OBJECT: Command =
    command(0x029B, &[Integer, Number, Number, Number, Variable]);
/// Place, text key, and the global that keeps the pickup.
pub(super) const CREATE_LOCKED_PROPERTY: Command =
    command(0x0517, &[Number, Number, Number, Label, Global]);
/// The same with the price before the text key.
pub(super) const CREATE_PROPERTY_FOR_SALE: Command =
    command(0x0518, &[Number, Number, Number, Global, Label, Global]);
/// Centre and half size of the start box and of the end box, the camera
/// position, then the reward.
pub(super) const ADD_STUNT_JUMP: Command = command(
    0x0814,
    &[
        Float, Float, Float, Float, Float, Float, Float, Float, Float, Float, Float, Float, Float,
        Float, Float, Integer,
    ],
);
/// A jump table: the variable, the number of cases, whether there is a default,
/// its address, then seven pairs of value and address.
pub(super) const SWITCH: Command = command(
    0x0871,
    &[
        Global, Integer, Integer, Integer, Integer, Integer, Integer, Integer, Integer, Integer,
        Integer, Integer, Integer, Integer, Integer, Integer, Integer, Integer,
    ],
);
const COLLECTIBLE: &[Kind] = &[Float, Float, Float, Global];
pub(super) const CREATE_SNAPSHOT: Command = command(0x0958, COLLECTIBLE);
pub(super) const CREATE_HORSESHOE: Command = command(0x0959, COLLECTIBLE);
pub(super) const CREATE_OYSTER: Command = command(0x095A, COLLECTIBLE);

/// The bit of an opcode that negates a condition.
const NEGATED: u16 = 0x8000;
/// Globals are addressed by byte, four to a global.
const GLOBAL_BYTES: u16 = 4;
const SHORT_LABEL_BYTES: usize = 8;

/// One command of the script with its arguments.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Call
{
    opcode: u16,
    pub(super) arguments: Vec<Argument>,
    /// Where the next command starts.
    end: usize,
}

impl Call
{
    pub(super) fn is(&self, command: &Command) -> bool
    {
        return self.opcode == command.opcode;
    }
}

pub(super) struct Script
{
    bytes: Vec<u8>,
    /// Where each named script starts, in order.
    names: Vec<(usize, String)>,
    /// The number each global is set to. `None` for a global set to different
    /// numbers: what it holds then depends on the moment.
    numbers: BTreeMap<u16, Option<f64>>,
}

impl Script
{
    pub(super) fn read(bytes: Vec<u8>) -> Self
    {
        let mut names = Vec::new();
        let mut numbers: BTreeMap<u16, Option<f64>> = BTreeMap::new();
        for (at, opcode) in bytes.array_windows::<2>().enumerate()
        {
            let opcode = u16::from_le_bytes(*opcode);
            if opcode == SCRIPT_NAME.opcode
            {
                if let Some(call) = call_at(&bytes, at, &SCRIPT_NAME)
                    && let [Argument::Label(name)] = call.arguments.as_slice()
                {
                    names.push((at, name.clone()));
                }
            }
            if opcode == SET_GLOBAL_FLOAT.opcode
            {
                if let Some(call) = call_at(&bytes, at, &SET_GLOBAL_FLOAT)
                    && let [Argument::Global(global), Argument::Float(value)] =
                        call.arguments.as_slice()
                {
                    numbers
                        .entry(*global)
                        .and_modify(|known| {
                            *known = known.filter(|known| return known.to_bits() == value.to_bits());
                        })
                        .or_insert(Some(*value));
                }
            }
        }
        return Self {
            bytes,
            names,
            numbers,
        };
    }

    /// Every call of the wanted commands in the whole file.
    pub(super) fn calls(&self, wanted: &[&Command]) -> Vec<Call>
    {
        return self.calls_in(0..self.bytes.len(), wanted);
    }

    /// The calls of the wanted commands in each script of this name.
    pub(super) fn named(&self, name: &str, wanted: &[&Command]) -> Vec<Vec<Call>>
    {
        let next_starts = self.names.iter().skip(1).map(|(start, _)| return *start);
        let ends = next_starts.chain([self.bytes.len()]);
        return self
            .names
            .iter()
            .zip(ends)
            .filter(|((_, known), _)| return known == name)
            .map(|((start, _), end)| return self.calls_in(*start..end, wanted))
            .collect();
    }

    fn calls_in(&self, range: Range<usize>, wanted: &[&Command]) -> Vec<Call>
    {
        return range
            .filter_map(|at| {
                let opcode = opcode_at(&self.bytes, at)?;
                let command = wanted.iter().find(|command| return command.opcode == opcode)?;
                return call_at(&self.bytes, at, command);
            })
            .collect();
    }

    /// `count` calls of one command that follow each other from an address on.
    pub(super) fn run(&self, address: i32, command: &Command, count: usize) -> Option<Vec<Call>>
    {
        let mut at = usize::try_from(address).ok()?;
        let mut calls = Vec::with_capacity(count);
        for _ in 0..count
        {
            let call = call_at(&self.bytes, at, command)?;
            at = call.end;
            calls.push(call);
        }
        return Some(calls);
    }

    /// The number an argument stands for, when the script gives one.
    fn number(&self, argument: &Argument, element: u8) -> Option<f64>
    {
        let global = match argument
        {
            Argument::Float(value) => return Some(*value),
            Argument::Global(global) => *global,
            Argument::GlobalArray { first, size } if element < *size =>
            {
                first.checked_add(u16::from(element))?
            }
            _ => return None,
        };
        return self.numbers.get(&global).copied().flatten();
    }

    /// The point that three arguments of a call give, counted from `first`.
    pub(super) fn point(&self, call: &Call, first: usize) -> Option<[f64; 3]>
    {
        return self.array_point(call, first, 0);
    }

    /// The same for one element of three arrays.
    pub(super) fn array_point(&self, call: &Call, first: usize, element: u8) -> Option<[f64; 3]>
    {
        let [x, y, z] = call.arguments.get(first..)?.first_chunk::<3>()?;
        return Some([
            self.number(x, element)?,
            self.number(y, element)?,
            self.number(z, element)?,
        ]);
    }
}

fn opcode_at(bytes: &[u8], at: usize) -> Option<u16>
{
    return Some(crate::read_u16(bytes, at)? & !NEGATED);
}

/// The call that starts here, if the opcode is the command's and each argument
/// is of the right type.
fn call_at(bytes: &[u8], at: usize, command: &Command) -> Option<Call>
{
    if opcode_at(bytes, at)? != command.opcode
    {
        return None;
    }
    let mut end = at.checked_add(2)?;
    let mut arguments = Vec::with_capacity(command.arguments.len());
    for kind in command.arguments
    {
        let (argument, next) = argument_at(bytes, end)?;
        if !is_kind(&argument, *kind)
        {
            return None;
        }
        arguments.push(argument);
        end = next;
    }
    return Some(Call {
        opcode: command.opcode,
        arguments,
        end,
    });
}

fn is_kind(argument: &Argument, kind: Kind) -> bool
{
    return match kind
    {
        Integer => matches!(argument, Argument::Integer(_)),
        Float => matches!(argument, Argument::Float(_)),
        Number => matches!(
            argument,
            Argument::Float(_) | Argument::Global(_) | Argument::GlobalArray { .. }
        ),
        Global => matches!(argument, Argument::Global(_)),
        Local => matches!(argument, Argument::Local(_)),
        Variable => matches!(argument, Argument::Global(_) | Argument::Local(_)),
        Label => matches!(argument, Argument::Label(_)),
    };
}

/// One argument and where the next one starts. An argument is a byte with its
/// type and then its value.
fn argument_at(bytes: &[u8], at: usize) -> Option<(Argument, usize)>
{
    let value = bytes.get(at.checked_add(1)?..)?;
    let (argument, length) = match *bytes.get(at)?
    {
        1 => (Argument::Integer(i32::from_le_bytes(*value.first_chunk()?)), 4),
        2 => (Argument::Global(global(value)?), 2),
        3 => (Argument::Local(u16::from_le_bytes(*value.first_chunk()?)), 2),
        4 => (Argument::Integer(i32::from(i8::from_le_bytes(*value.first_chunk()?))), 1),
        5 => (Argument::Integer(i32::from(i16::from_le_bytes(*value.first_chunk()?))), 2),
        6 =>
        {
            let number = f32::from_le_bytes(*value.first_chunk()?);
            (Argument::Float(f64::from(number.is_finite().then_some(number)?)), 4)
        }
        // The first element, the variable with the index, the size, a flag.
        7 => (Argument::GlobalArray { first: global(value)?, size: *value.get(4)? }, 6),
        9 => (Argument::Label(label(value.get(..SHORT_LABEL_BYTES)?)?), SHORT_LABEL_BYTES),
        14 =>
        {
            let length = usize::from(*value.first()?);
            let end = length.checked_add(1)?;
            (Argument::Label(label(value.get(1..end)?)?), end)
        }
        _ => return None,
    };
    return Some((argument, at.checked_add(1)?.checked_add(length)?));
}

fn global(value: &[u8]) -> Option<u16>
{
    let address = u16::from_le_bytes(*value.first_chunk()?);
    return address.is_multiple_of(GLOBAL_BYTES).then(|| return address.checked_div(GLOBAL_BYTES))?;
}

/// A text key: letters, digits and underscores, filled up with zeros.
fn label(bytes: &[u8]) -> Option<String>
{
    let text = bytes.split(|byte| return *byte == 0).next()?;
    let is_key = !text.is_empty()
        && text.iter().all(|byte| return byte.is_ascii_alphanumeric() || *byte == b'_');
    return is_key.then(|| return String::from_utf8_lossy(text).into_owned());
}
