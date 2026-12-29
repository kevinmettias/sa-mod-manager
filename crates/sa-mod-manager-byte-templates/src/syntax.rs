//! What a template says, whichever of the two languages it says it in.

mod scalar;

pub(crate) use self::scalar::{Scalar, text_kind};

use crate::dialect::Dialect;
use crate::fault::Place;
use crate::names::{Name, Names};
use crate::natives::{LibraryType, Run};
use crate::preparation::Pragmas;
use sa_mod_manager_byte_editing::values::{Endian, TextKind};
use std::collections::HashMap;
use std::sync::Arc;

/// How often a name may stand for a name that stands for another.
pub(crate) const MOST_NAMES: usize = 64;

/// Counts the declarations of types of a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TypeId(pub u32);

#[derive(Debug)]
pub(crate) struct Program
{
    pub dialect: Dialect,
    pub names: Names,
    pub files: Vec<String>,
    pub pragmas: Pragmas,
    pub types: Vec<TypeDeclaration>,
    pub functions: Vec<Function>,
    /// What each name that is called turned out to be.
    pub callees: Vec<Callee>,
    /// The types that were used before they were declared.
    pub late_types: Vec<Option<TypeId>>,
    /// What each name with `::` in it turned out to be.
    pub paths: Vec<PathMeaning>,
    /// The entries of enumerations that may be named without their enumeration.
    pub entries: HashMap<Name, (TypeId, usize)>,
    pub body: Vec<Statement>,
    /// The templates that a script can run over the file.
    pub templates: Vec<OtherTemplate>,
    /// The first of them runs before the script.
    pub begins_with_template: bool,
    /// The function that runs after everything else.
    pub main: Option<usize>,
}

/// A template that a script uses. Its types and variables are known in the script.
#[derive(Debug)]
pub(crate) struct OtherTemplate
{
    /// The name of its file, without a folder.
    pub name: String,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub(crate) enum Callee
{
    Function(usize),
    Native(Run),
    /// One that writes into something that it is given.
    Writer(Run),
    Unknown(Arc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PathMeaning
{
    Entry(TypeId, usize),
    Variable(Name),
    Unknown(Arc<str>),
}

/// A type where it is used.
#[derive(Clone, Debug)]
pub(crate) struct TypeUse
{
    pub base: TypeBase,
    pub endian: Option<Endian>,
    pub arguments: Vec<TypeArgument>,
    /// As it is written, to be shown.
    pub label: Name,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TypeBase
{
    Plain(Scalar),
    /// A text that goes on until there is a zero.
    Ended(TextKind),
    /// A text that only the template itself has.
    Str,
    Auto,
    Nothing,
    Padding,
    Declared(TypeId),
    /// Counted by `Program::late_types`.
    Late(usize),
    /// What a type with parameters was given for this one.
    Parameter(Name),
    Library(LibraryType),
}

#[derive(Clone, Debug)]
pub(crate) enum TypeArgument
{
    Type(TypeUse),
    Value(Expression),
}

#[derive(Debug)]
pub(crate) struct TypeDeclaration
{
    pub name: Name,
    pub parameters: Vec<TypeParameter>,
    pub kind: TypeKind,
    pub attributes: Vec<Attribute>,
}

#[derive(Debug)]
pub(crate) struct TypeParameter
{
    pub name: Name,
    pub is_value: bool,
}

#[derive(Debug)]
pub(crate) enum TypeKind
{
    /// Only its name was said so far.
    Announced,
    Group(Group),
    Enumeration { underlying: TypeUse, entries: Vec<EnumEntry> },
    Bits(Vec<Statement>),
    Alias { to: TypeUse, size: Option<ArraySize> },
}

#[derive(Debug)]
pub(crate) struct Group
{
    pub is_union: bool,
    pub parents: Vec<TypeUse>,
    /// What has to be given to it where it is placed.
    pub takes: Vec<Parameter>,
    pub body: Vec<Statement>,
    /// The order of bytes of the file it was made of, when it is a whole template.
    pub file: Option<Endian>,
}

#[derive(Debug)]
pub(crate) struct EnumEntry
{
    pub name: Name,
    pub from: Option<Expression>,
    /// The last value, when the entry stands for a range.
    pub to: Option<Expression>,
}

#[derive(Clone, Debug)]
pub(crate) enum ArraySize
{
    Count(Expression),
    /// `[]`: until there is nothing.
    Open,
    While(Expression),
}

#[derive(Debug)]
pub(crate) struct Function
{
    pub takes: Vec<Parameter>,
    pub returns: Option<TypeUse>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub(crate) struct Parameter
{
    pub name: Name,
    pub type_use: TypeUse,
    /// Whether what is given can be changed through it.
    pub is_reference: bool,
    /// Whether it takes everything that is left.
    pub is_rest: bool,
    pub default: Option<Expression>,
}

#[derive(Debug)]
pub(crate) struct Statement
{
    pub kind: StatementKind,
    pub place: Place,
}

#[derive(Debug)]
pub(crate) enum StatementKind
{
    Declare(Box<Declaration>),
    Do(Expression),
    /// Each `if` and `else if` with its body, of which the first that holds is run.
    If { arms: Vec<(Expression, Vec<Statement>)>, otherwise: Vec<Statement> },
    While { condition: Expression, body: Vec<Statement> },
    DoWhile { body: Vec<Statement>, condition: Expression },
    For(Box<ForLoop>),
    /// Goes on from the arm that fits until there is a `break`.
    Switch { of: Expression, arms: Vec<SwitchArm> },
    /// Runs the one arm that fits.
    Match { of: Vec<Expression>, arms: Vec<MatchArm> },
    Block(Vec<Statement>),
    Try { body: Vec<Statement>, otherwise: Vec<Statement> },
    Return(Option<Expression>),
    Break,
    Continue,
}

#[derive(Debug)]
pub(crate) struct ForLoop
{
    pub before: Vec<Statement>,
    pub condition: Option<Expression>,
    pub step: Vec<Expression>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub(crate) struct SwitchArm
{
    /// `None` is the one for everything else.
    pub value: Option<Expression>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub(crate) struct MatchArm
{
    /// For each value the choices of which one has to fit.
    pub fits: Vec<Vec<Fit>>,
    pub body: Vec<Statement>,
}

#[derive(Debug)]
pub(crate) enum Fit
{
    Anything,
    Value(Expression),
    Range(Expression, Expression),
}

/// Where a declared thing lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role
{
    /// In the file.
    Placed,
    /// In the template only.
    Local,
    Constant,
    /// Given by whoever runs the template.
    Input,
    /// Handed to whoever runs the template.
    Output,
}

#[derive(Debug)]
pub(crate) struct Declaration
{
    /// Without one it takes its room and is not shown.
    pub name: Option<Name>,
    pub type_use: TypeUse,
    pub role: Role,
    pub size: Option<ArraySize>,
    /// The type of the number that says where the thing is.
    pub pointer: Option<TypeUse>,
    /// How many bits it has.
    pub bits: Option<Expression>,
    pub at: Option<Expression>,
    /// Which bytes it is in, when it is not the file.
    pub section: Option<Expression>,
    pub initial: Option<Expression>,
    /// What a group is given that asks for something.
    pub arguments: Vec<Expression>,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttributeKind
{
    Color,
    /// A colour with blue in the upper byte, as a number.
    ColorOfTemplate,
    Name,
    Comment,
    /// A function that gives the text for a value.
    Format,
    /// `format=hex`: how a number is written.
    Radix,
    Transform,
    Hidden,
    Inline,
    Export,
    /// How many bytes the thing takes, whatever its members take.
    Size,
    /// The next thing begins where this one does.
    NoAddress,
    BitOrder,
    PointerBase,
    /// One that changes nothing here.
    Other,
}

#[derive(Debug)]
pub(crate) struct Attribute
{
    pub kind: AttributeKind,
    pub name: Name,
    pub arguments: Vec<Expression>,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub(crate) struct Expression
{
    pub kind: ExpressionKind,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnaryOperator
{
    Minus,
    Plus,
    Not,
    Flip,
    /// `*x`: what a pointer points at.
    Follow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BinaryOperator
{
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitOr,
    BitXor,
    And,
    Or,
    Xor,
    Equal,
    Unequal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

#[derive(Clone, Debug)]
pub(crate) enum ExpressionKind
{
    Whole(i128),
    Real(f64),
    Text(Arc<[u8]>),
    Character(u32),
    Flag(bool),
    /// A variable or a field, and how it is called when it stands in the namespace around it.
    Name(Name, Option<Name>),
    /// Counted by `Program::paths`.
    Path(usize),
    This,
    Parent,
    /// `$`: where the next thing is placed.
    Here,
    /// `$[x]`
    ByteAt(Box<Expression>),
    Member(Box<Expression>, Name),
    Index(Box<Expression>, Box<Expression>),
    Unary(UnaryOperator, Box<Expression>),
    Binary(BinaryOperator, Box<(Expression, Expression)>),
    Choice(Box<(Expression, Expression, Expression)>),
    /// `a = b`, or `a += b` with the operator.
    Assign(Option<BinaryOperator>, Box<(Expression, Expression)>),
    /// `++x`, `x--`
    Step { target: Box<Expression>, is_up: bool, is_before: bool },
    Cast(Box<TypeUse>, Box<Expression>),
    /// Counted by `Program::callees`.
    Call(usize, Vec<Expression>),
    /// A function that is handed on, or a variable when there is no such function.
    Function(usize, Option<Name>),
    SizeOfType(Box<TypeUse>),
    NameOfType(Box<TypeUse>),
    SizeOf(Box<Expression>),
    AddressOf(Box<Expression>),
    NameOfTypeOf(Box<Expression>),
    ParentOf(Box<Expression>),
    Exists(Box<Expression>),
    FunctionExists(usize),
    List(Vec<Expression>),
    /// `(a, b)`: all of them in turn, of which the last is what it comes to.
    Sequence(Vec<Expression>),
}
