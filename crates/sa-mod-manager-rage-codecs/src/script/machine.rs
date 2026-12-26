//! Follows the script stack through the code in address order.
//!
//! The compiler writes a function in front of the first call that needs it and
//! jumps over it, so one function's code can stand in the middle of another's.
//! The stack of the outer function waits until the inner one ends.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::instruction::{Instruction, opcode};
use super::operand::{Operand, Place, Root};
use super::{Action, ScriptEvent};

/// A function whose code surrounds the one being read.
struct Outer
{
    /// Where its code goes on.
    resumes: usize,
    function: usize,
    stack: Vec<Operand>,
}

/// The constants on the script stack while the code is read.
#[derive(Default)]
pub(super) struct Machine
{
    stack: Vec<Operand>,
    /// The entry of the function being read; 0 is the script itself.
    function: usize,
    outer: Vec<Outer>,
    /// The words each function read so far returns.
    results: BTreeMap<usize, usize>,
    /// Where the instruction before this one jumped, if it did.
    jumped: Option<usize>,
}

impl Machine
{
    /// Run the instruction at `address`. `parameters` tells how many words the
    /// function at an address takes, when there is one.
    pub(super) fn step(
        &mut self,
        address: usize,
        instruction: &Instruction<'_>,
        parameters: impl Fn(usize) -> Option<usize>,
    ) -> Option<ScriptEvent>
    {
        while let Some(outer) = self.outer.pop_if(|outer| outer.resumes == address)
        {
            self.function = outer.function;
            self.stack = outer.stack;
        }
        let jumped = self.jumped.take();
        let action = match instruction.opcode
        {
            opcode::JUMP =>
            {
                self.jumped = instruction.target();
                None
            }
            opcode::ENTER =>
            {
                self.enter(address, jumped);
                None
            }
            opcode::RETURN =>
            {
                self.results.entry(self.function).or_insert(instruction.byte(1));
                self.stack.clear();
                None
            }
            opcode::SCRIPT_CALL => Some(self.call(instruction.target()?, &parameters)),
            opcode::NATIVE_CALL =>
            {
                let arguments = self.pop_many(instruction.byte(0));
                self.push_unknown(instruction.byte(1));
                Some(Action::Native { hash: instruction.native(), arguments })
            }
            opcode::SWITCH =>
            {
                self.pop();
                Some(Action::Switch(instruction.cases().collect()))
            }
            opcode::STORE_WORD | opcode::STORE_PROTECTED | opcode::STORE_TEXT =>
            {
                let address = self.pop();
                let value = self.pop();
                store(&address, vec![value])
            }
            opcode::STORE_AND_KEEP_ADDRESS =>
            {
                let value = self.pop();
                store(self.stack.last()?, vec![value])
            }
            opcode::STORE_WORDS =>
            {
                let address = self.pop();
                let count = self.pop_count();
                let words = self.pop_many(count);
                store(&address, words)
            }
            _ =>
            {
                self.work_out(instruction);
                None
            }
        };
        return Some(ScriptEvent { address, function: self.function, action: action? });
    }

    /// The instructions that only change the stack.
    fn work_out(&mut self, instruction: &Instruction<'_>)
    {
        match instruction.opcode
        {
            opcode::PUSH_SHORT | opcode::PUSH_INTEGER =>
            {
                self.stack.push(Operand::Integer(instruction.integer()));
            }
            opcode::PUSH_FLOAT => self.stack.push(Operand::Float(instruction.float())),
            opcode::PUSH_STRING => self.stack.push(Operand::Text(Rc::from(instruction.text()))),
            opcode::ADD =>
            {
                let right = self.pop();
                self.replace_top(|left| return left.plus(&right));
            }
            opcode::ADD_FLOATS => self.calculate(|left, right| return left + right),
            opcode::SUBTRACT_FLOATS => self.calculate(|left, right| return left - right),
            opcode::MULTIPLY_FLOATS => self.calculate(|left, right| return left * right),
            opcode::DIVIDE_FLOATS => self.calculate(|left, right| return left / right),
            opcode::SUBTRACT..=opcode::REMAINDER
            | opcode::EQUAL..=opcode::AT_MOST
            | opcode::FLOAT_REMAINDER
            | opcode::FLOAT_EQUAL..=opcode::FLOAT_AT_MOST
            | opcode::AND..=opcode::EXCLUSIVE_OR =>
            {
                self.pop();
                self.replace_top(|_| return Operand::Unknown);
            }
            opcode::NOT | opcode::FLOAT_TO_INTEGER =>
            {
                self.replace_top(|_| return Operand::Unknown);
            }
            opcode::NEGATE_INTEGER | opcode::NEGATE_FLOAT => self.replace_top(Operand::negated),
            opcode::INTEGER_TO_FLOAT => self.replace_top(Operand::as_float),
            opcode::ADD_VECTORS..=opcode::DIVIDE_VECTORS =>
            {
                self.pop_many(6);
                self.push_unknown(3);
            }
            opcode::NEGATE_VECTOR =>
            {
                self.pop_many(3);
                self.push_unknown(3);
            }
            opcode::REPEAT_AS_VECTOR =>
            {
                let value = self.pop();
                self.stack.extend([value.clone(), value.clone(), value]);
            }
            opcode::JUMP_IF_FALSE | opcode::JUMP_IF_TRUE | opcode::DROP =>
            {
                self.pop();
            }
            opcode::DUPLICATE =>
            {
                let value = self.pop();
                self.stack.extend([value.clone(), value]);
            }
            opcode::READ_WORD | opcode::READ_PROTECTED =>
            {
                self.replace_top(|address| return address.word_at(0));
            }
            opcode::LOAD_WORDS =>
            {
                let address = self.pop();
                let count = i32::try_from(self.pop_count()).unwrap_or(0);
                self.stack.extend((0..count).map(|word| address.word_at(word)));
            }
            opcode::FIRST_FRAME_ADDRESS..=opcode::LAST_FRAME_ADDRESS =>
            {
                let number = instruction.opcode.saturating_sub(opcode::FIRST_FRAME_ADDRESS);
                self.stack.push(Operand::Address(Place::new(Root::Frame(i32::from(number)))));
            }
            opcode::FRAME_ADDRESS => self.push_address(Root::Frame),
            opcode::LOCAL_ADDRESS => self.push_address(Root::Local),
            opcode::GLOBAL_ADDRESS => self.push_address(Root::Global),
            opcode::ELEMENT_ADDRESS =>
            {
                let array = self.pop();
                let _element_words = self.pop();
                self.replace_top(|index| return array.element(&index));
            }
            opcode::PUSH_NO_TEXT => self.push_unknown(1),
            opcode::NUMBER_TO_TEXT..=opcode::APPEND_NUMBER =>
            {
                self.pop_many(2);
            }
            opcode::ADDRESS_OF_PROTECTED => {}
            small if small > opcode::LAST_NAMED =>
            {
                let value = i32::from(small).saturating_sub(opcode::SMALL_INTEGER_ZERO);
                self.stack.push(Operand::Integer(value));
            }
            _ => self.stack.clear(),
        }
    }

    /// Work out a number the script writes as a sum of constants.
    fn calculate(&mut self, formula: impl FnOnce(f32, f32) -> f32)
    {
        let right = self.pop();
        self.replace_top(|left| match (left, right)
        {
            (Operand::Float(left), Operand::Float(right)) => Operand::Float(formula(left, right)),
            _ => Operand::Unknown,
        });
    }

    fn enter(&mut self, address: usize, jumped: Option<usize>)
    {
        if let Some(resumes) = jumped
        {
            self.outer.push(Outer {
                resumes,
                function: self.function,
                stack: std::mem::take(&mut self.stack),
            });
        }
        self.function = address;
        self.stack.clear();
    }

    fn call(
        &mut self,
        function: usize,
        parameters: &impl Fn(usize) -> Option<usize>,
    ) -> Action
    {
        let count = parameters(function).unwrap_or(self.stack.len());
        let arguments = self.pop_many(count);
        self.push_unknown(self.results.get(&function).copied().unwrap_or(0));
        return Action::Call { function, arguments };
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

    /// Turn the number on the stack into the address of that variable.
    fn push_address(&mut self, root: impl FnOnce(i32) -> Root)
    {
        self.replace_top(|number| match number
        {
            Operand::Integer(number) => Operand::Address(Place::new(root(number))),
            _ => Operand::Unknown,
        });
    }

    fn push_unknown(&mut self, count: usize)
    {
        self.stack.extend(std::iter::repeat_n(Operand::Unknown, count));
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
        let mut operands: Vec<Operand> = (0..count).map(|_| self.pop()).collect();
        operands.reverse();
        return operands;
    }
}

fn store(address: &Operand, words: Vec<Operand>) -> Option<Action>
{
    return address.pointed().map(|place| Action::Store { place, words });
}
