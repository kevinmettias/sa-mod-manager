//! Compiled scripts (SCO): the container and a reader for the constants its
//! bytecode passes to native functions and stores in arrays.
//!
//! The bytecode is walked once in address order and never executed. Only
//! straight-line constants are followed; anything computed is unknown.

use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, read_u32, to_usize};

pub(crate) const PLAIN_MAGIC: u32 = 0x0D52_4353;
pub(crate) const ENCRYPTED_MAGIC: u32 = 0x0E72_6373;
pub(crate) const HEADER_BYTES: usize = 24;
/// Whole cipher blocks, decrypted together as the reader reaches them.
const DECRYPTED_BYTES: usize = 4096;
/// A switch over 255 cases.
const LONGEST_INSTRUCTION: usize = 2 + 255 * 8;

/// A value the bytecode pushes, as far as it is constant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operand
{
    Integer(i32),
    Float(f32),
    /// A text label.
    Text,
    /// The address of a local variable.
    Local(i32),
    /// The address of one element of a local array.
    Element
    {
        array: i32,
        index: Option<i32>,
    },
    /// One word of a local array's element.
    Component
    {
        array: i32,
        word: usize,
    },
    Unknown,
}

/// What the bytecode does with its constants.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptEvent
{
    /// A call of a native function.
    NativeCall(Vec<Operand>),
    /// A call of the script's own function. How many arguments it takes is not
    /// stored at the call, so every constant pushed since the last branch is
    /// listed.
    ScriptCall(Vec<Operand>),
    /// Consecutive words stored in one element of a local array.
    ElementStore
    {
        array: i32,
        index: i32,
        words: Vec<Operand>,
    },
}

/// A script's events in address order. The code is decrypted as it is read, so
/// a caller that stops early does not pay for the rest.
pub struct ScriptEvents<'a>
{
    cipher: &'a ArchiveCipher,
    code: Vec<u8>,
    /// The code before this offset is plain.
    plain_bytes: usize,
    position: usize,
    walker: Walker,
}

impl<'a> ScriptEvents<'a>
{
    pub fn new(bytes: &[u8], cipher: &'a ArchiveCipher) -> Result<Self, CodecError>
    {
        let magic = read_u32(bytes, 0).ok_or_else(truncated)?;
        let code_bytes = to_usize(read_u32(bytes, 4).ok_or_else(truncated)?)?;
        let code = bytes
            .get(HEADER_BYTES..)
            .and_then(|body| body.get(..code_bytes))
            .ok_or_else(truncated)?
            .to_vec();
        let plain_bytes = match magic
        {
            PLAIN_MAGIC => code_bytes,
            ENCRYPTED_MAGIC => 0,
            _ => return Err(CodecError::new("not a compiled script")),
        };
        return Ok(Self { cipher, code, plain_bytes, position: 0, walker: Walker::default() });
    }

    /// Run one instruction.
    fn step(&mut self) -> Result<Option<ScriptEvent>, CodecError>
    {
        let needed = self.position.saturating_add(LONGEST_INSTRUCTION).min(self.code.len());
        while self.plain_bytes < needed
        {
            let end = self.plain_bytes.saturating_add(DECRYPTED_BYTES).min(self.code.len());
            if let Some(encrypted) = self.code.get_mut(self.plain_bytes..end)
            {
                self.cipher.decrypt(encrypted);
            }
            self.plain_bytes = end;
        }
        let (&opcode, after) = self
            .code
            .get(self.position..)
            .and_then(<[u8]>::split_first)
            .ok_or_else(truncated)?;
        let operand_bytes = operand_length(opcode, after)?;
        let operand = after.get(..operand_bytes).ok_or_else(truncated)?;
        self.position = self.position.saturating_add(operand_bytes).saturating_add(1);
        return Ok(self.walker.step(opcode, operand));
    }
}

impl Iterator for ScriptEvents<'_>
{
    type Item = Result<ScriptEvent, CodecError>;

    fn next(&mut self) -> Option<Self::Item>
    {
        while self.position < self.code.len()
        {
            match self.step()
            {
                Ok(None) => {}
                Ok(Some(event)) => return Some(Ok(event)),
                Err(err) =>
                {
                    self.position = self.code.len();
                    return Some(Err(err));
                }
            }
        }
        return None;
    }
}

fn truncated() -> CodecError
{
    return CodecError::new("truncated script");
}

mod opcode
{
    pub(super) const NEGATE_INTEGER: u8 = 7;
    pub(super) const NEGATE_FLOAT: u8 = 19;
    pub(super) const INTEGER_TO_FLOAT: u8 = 37;
    pub(super) const PUSH_SHORT: u8 = 40;
    pub(super) const PUSH_INTEGER: u8 = 41;
    pub(super) const PUSH_FLOAT: u8 = 42;
    pub(super) const NATIVE_CALL: u8 = 45;
    pub(super) const SCRIPT_CALL: u8 = 46;
    pub(super) const READ_ADDRESS: u8 = 49;
    pub(super) const LOAD_WORDS: u8 = 52;
    pub(super) const STORE_WORDS: u8 = 53;
    pub(super) const LOCAL_ADDRESS: u8 = 63;
    pub(super) const ELEMENT_ADDRESS: u8 = 65;
    pub(super) const SWITCH: u8 = 66;
    pub(super) const PUSH_STRING: u8 = 67;
    pub(super) const READ_PROTECTED: u8 = 76;
    pub(super) const LAST_NAMED: u8 = 79;
    /// Opcodes from here on push `opcode - SMALL_INTEGER_ZERO`.
    pub(super) const SMALL_INTEGER_ZERO: u8 = 96;
}

/// The operand bytes after `opcode`; `after` starts with them.
fn operand_length(opcode: u8, after: &[u8]) -> Result<usize, CodecError>
{
    let counted = |bytes_each: usize| {
        let count = usize::from(after.first().copied().unwrap_or(0));
        return count.saturating_mul(bytes_each).saturating_add(1);
    };
    return match opcode
    {
        opcode::PUSH_SHORT | 48 => Ok(2),
        34..=36 | opcode::PUSH_INTEGER | opcode::PUSH_FLOAT | opcode::SCRIPT_CALL => Ok(4),
        opcode::NATIVE_CALL => Ok(6),
        47 => Ok(3),
        opcode::SWITCH => Ok(counted(8)),
        opcode::PUSH_STRING => Ok(counted(1)),
        69..=72 => Ok(1),
        0 => Err(CodecError::new("the script holds an unknown instruction")),
        _ => Ok(0),
    };
}

/// The constants on the script stack while the code is read.
#[derive(Default)]
struct Walker
{
    stack: Vec<Operand>,
}

impl Walker
{
    fn step(&mut self, opcode: u8, operand: &[u8]) -> Option<ScriptEvent>
    {
        match opcode
        {
            opcode::PUSH_SHORT =>
            {
                let value = <[u8; 2]>::try_from(operand).map_or(0, i16::from_le_bytes);
                self.stack.push(Operand::Integer(i32::from(value)));
            }
            opcode::PUSH_INTEGER => self.stack.push(Operand::Integer(word(operand).cast_signed())),
            opcode::PUSH_FLOAT => self.stack.push(Operand::Float(f32::from_bits(word(operand)))),
            opcode::PUSH_STRING => self.stack.push(Operand::Text),
            opcode::NEGATE_INTEGER | opcode::NEGATE_FLOAT => self.replace_top(negated),
            opcode::INTEGER_TO_FLOAT => self.replace_top(as_float),
            opcode::LOCAL_ADDRESS => self.replace_top(|operand| match operand
            {
                Operand::Integer(index) => Operand::Local(index),
                _ => Operand::Unknown,
            }),
            opcode::READ_ADDRESS | opcode::READ_PROTECTED =>
            {
                self.replace_top(|_| Operand::Unknown);
            }
            opcode::ELEMENT_ADDRESS => self.push_element_address(),
            opcode::LOAD_WORDS => self.load_words(),
            opcode::STORE_WORDS => return self.store_words(),
            opcode::NATIVE_CALL => return Some(self.call_native(operand)),
            opcode::SCRIPT_CALL =>
            {
                return Some(ScriptEvent::ScriptCall(std::mem::take(&mut self.stack)));
            }
            _ if opcode > opcode::LAST_NAMED =>
            {
                let value = i32::from(opcode)
                    .saturating_sub(i32::from(opcode::SMALL_INTEGER_ZERO));
                self.stack.push(Operand::Integer(value));
            }
            _ => self.stack.clear(),
        }
        return None;
    }

    fn pop(&mut self) -> Operand
    {
        return self.stack.pop().unwrap_or(Operand::Unknown);
    }

    fn replace_top(&mut self, change: impl FnOnce(Operand) -> Operand)
    {
        let top = self.pop();
        self.stack.push(change(top));
    }

    fn push_element_address(&mut self)
    {
        let base = self.pop();
        let _element_words = self.pop();
        let index = match self.pop()
        {
            Operand::Integer(index) => Some(index),
            _ => None,
        };
        self.stack.push(match base
        {
            Operand::Local(array) => Operand::Element { array, index },
            _ => Operand::Unknown,
        });
    }

    fn load_words(&mut self)
    {
        let address = self.pop();
        let count = self.pop_count();
        for word in 0..count
        {
            self.stack.push(match address
            {
                Operand::Element { array, .. } => Operand::Component { array, word },
                _ => Operand::Unknown,
            });
        }
    }

    fn store_words(&mut self) -> Option<ScriptEvent>
    {
        let address = self.pop();
        let count = self.pop_count();
        let words = self.pop_many(count);
        return match address
        {
            Operand::Element { array, index: Some(index) } =>
            {
                Some(ScriptEvent::ElementStore { array, index, words })
            }
            _ => None,
        };
    }

    fn call_native(&mut self, operand: &[u8]) -> ScriptEvent
    {
        let mut counts = operand.iter().copied().map(usize::from);
        let arguments = counts.next().unwrap_or(0);
        let results = counts.next().unwrap_or(0);
        let arguments = self.pop_many(arguments);
        for _ in 0..results
        {
            self.stack.push(Operand::Unknown);
        }
        return ScriptEvent::NativeCall(arguments);
    }

    fn pop_count(&mut self) -> usize
    {
        return match self.pop()
        {
            // An element is never wider than the arguments a call can take.
            Operand::Integer(count) => usize::from(u8::try_from(count).unwrap_or(0)),
            _ => 0,
        };
    }

    /// The last `count` operands in push order.
    fn pop_many(&mut self, count: usize) -> Vec<Operand>
    {
        let mut operands = Vec::with_capacity(count);
        for _ in 0..count
        {
            operands.push(self.pop());
        }
        operands.reverse();
        return operands;
    }
}

fn word(operand: &[u8]) -> u32
{
    return read_u32(operand, 0).unwrap_or(0);
}

fn negated(operand: Operand) -> Operand
{
    return match operand
    {
        Operand::Integer(value) => Operand::Integer(value.wrapping_neg()),
        Operand::Float(value) => Operand::Float(-value),
        _ => Operand::Unknown,
    };
}

fn as_float(operand: Operand) -> Operand
{
    return match operand
    {
        #[expect(clippy::cast_precision_loss, reason = "the game makes the same conversion")]
        Operand::Integer(value) => Operand::Float(value as f32),
        _ => Operand::Unknown,
    };
}
