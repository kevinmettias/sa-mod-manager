//! Compiled scripts (SCO): the container and a reader for what its bytecode
//! passes to functions and stores in variables.
//!
//! The bytecode is walked once in address order and never executed. Constants
//! and the variables they are kept in are followed; anything computed is
//! unknown.

mod instruction;
mod machine;
mod operand;

use crate::archive_cipher::ArchiveCipher;
use crate::{CodecError, read_u32, to_usize};

pub use operand::{Element, Operand, Place, Root};

use instruction::{Instruction, opcode};
use machine::Machine;

pub(crate) const PLAIN_MAGIC: u32 = 0x0D52_4353;
pub(crate) const ENCRYPTED_MAGIC: u32 = 0x0E72_6373;
pub(crate) const HEADER_BYTES: usize = 24;
/// Whole cipher blocks, decrypted together as the reader reaches them.
const DECRYPTED_BYTES: usize = 4096;

/// Something a script does with what it has on its stack.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptEvent
{
    /// Where the instruction is in the code.
    pub address: usize,
    /// The entry of the function it belongs to, or 0 for the script itself.
    pub function: usize,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action
{
    /// A call of a function of the game.
    Native
    {
        hash: u32,
        arguments: Vec<Operand>,
    },
    /// A call of the script's own function.
    Call
    {
        function: usize,
        arguments: Vec<Operand>,
    },
    /// Consecutive words, or one text, stored in a variable.
    Store
    {
        place: Place,
        words: Vec<Operand>,
    },
    /// A choice by number: each value with the address of its code.
    Switch(Vec<(i32, usize)>),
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
    machine: Machine,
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
        return Ok(Self { cipher, code, plain_bytes, position: 0, machine: Machine::default() });
    }

    /// Run one instruction.
    fn step(&mut self) -> Result<Option<ScriptEvent>, CodecError>
    {
        let needed = self.position.saturating_add(instruction::LONGEST).min(self.code.len());
        while self.plain_bytes < needed
        {
            let end = self.plain_bytes.saturating_add(DECRYPTED_BYTES).min(self.code.len());
            if let Some(encrypted) = self.code.get_mut(self.plain_bytes..end)
            {
                self.cipher.decrypt(encrypted);
            }
            self.plain_bytes = end;
        }
        let plain = self.code.get(..self.plain_bytes).unwrap_or(&[]);
        let address = self.position;
        let instruction = Instruction::read(plain.get(address..).unwrap_or(&[]))?;
        self.position = address.saturating_add(instruction.length());
        return Ok(self.machine.step(address, &instruction, |function| {
            return parameters(plain, function);
        }));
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

/// The words the function at `entry` takes. A function stands in front of the
/// first call of it, so its entry is plain by then.
fn parameters(plain: &[u8], entry: usize) -> Option<usize>
{
    let entry = Instruction::read(plain.get(entry..)?).ok()?;
    return (entry.opcode == opcode::ENTER).then(|| entry.byte(0));
}

fn truncated() -> CodecError
{
    return CodecError::new("truncated script");
}
