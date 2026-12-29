//! From the words of a template to what it says. What both languages have in common,
//! expressions and the flow of control, is read here once; `patterns` and `templates` read
//! what each of them says in its own way.

mod cursor;
mod expressions;
mod known_types;
mod library;
mod linking;
mod patterns;
mod statements;
mod templates;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::dialect::{Dialect, Includes};
use crate::fault::{Fault, Place, Refusal, STACK_BYTES, stack_place};
use crate::names::Name;
use crate::preparation::Preparation;
use crate::syntax::{OtherTemplate, Function, Program, Statement, TypeBase, TypeDeclaration, TypeId, TypeKind};
use crate::words::{Token, Word};
use std::collections::{HashMap, HashSet};

/// What a statement stands in, which decides what `u32 x;` means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context
{
    Top,
    /// The body of a structure or union.
    Group,
    Bits,
    Function,
}

/// A name with the namespace it was used in, to be looked up when everything is read.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Use
{
    space: String,
    name: String,
}

struct Parser<'i>
{
    preparation: Preparation<'i>,
    tokens: Vec<Token>,
    at: usize,
    /// Whether the first half of a `>>` was read already, as in `A<B<u32>>`.
    is_half: bool,
    /// Whether a `>` ends what is being read.
    is_in_angles: bool,
    context: Context,
    stack_start: usize,
    /// The namespace, `a::b`.
    space: String,
    /// The namespace that all of the file that is being read stands in.
    file_space: String,
    /// Whether that file belongs to the usual library of `ImHex`.
    is_in_library: bool,
    /// `import a.b as c;` makes `c` stand for `a::b`.
    aliases: HashMap<String, String>,
    /// The parameters of the type that is being read, and whether each is a value.
    parameters: Vec<(Name, bool)>,
    types: Vec<TypeDeclaration>,
    type_ids: HashMap<String, TypeId>,
    late_types: Vec<Use>,
    /// Types that a template calls `local`, so that nothing of them is in the file.
    local_types: HashSet<TypeId>,
    functions: Vec<Function>,
    function_ids: HashMap<String, usize>,
    library_functions: HashSet<usize>,
    called: Vec<Use>,
    called_ids: HashMap<Use, usize>,
    paths: Vec<Use>,
    /// Variables that stand in a namespace.
    variables: HashSet<String>,
    entries: HashMap<Name, (TypeId, usize)>,
    body: Vec<Statement>,
    templates: Vec<OtherTemplate>,
    begins_with_template: bool,
}

/// Reads a script. `first` is a template, its name and its text, that is run before it. The ones that the script
/// runs itself are asked for by their names.
pub(crate) fn parse_script(text: &str, first: Option<(&str, &str)>, includes: &dyn Includes) -> Result<Program, Fault>
{
    let mut parser = Parser::new(Preparation::new(Dialect::Script, includes));
    let read = parser.script(text, first);
    return match read
    {
        Ok(()) => Ok(parser.link()),
        Err(refusal) => Err(refusal.into_fault(&parser.preparation.files)),
    };
}

/// The name of a file without the folders before it.
pub(crate) fn last_part(path: &str) -> &str
{
    return path.rsplit(['/', '\\']).next().unwrap_or(path);
}

/// Reads a whole template, with every file it asks for.
pub(crate) fn parse(text: &str, dialect: Dialect, includes: &dyn Includes) -> Result<Program, Fault>
{
    let mut parser = Parser::new(Preparation::new(dialect, includes));
    let read = parser.whole(text);
    return match read
    {
        Ok(()) => Ok(parser.link()),
        Err(refusal) => Err(refusal.into_fault(&parser.preparation.files)),
    };
}

impl<'i> Parser<'i>
{
    fn new(preparation: Preparation<'i>) -> Self
    {
        return Self {
            preparation,
            tokens: Vec::new(),
            at: 0,
            is_half: false,
            is_in_angles: false,
            context: Context::Top,
            stack_start: stack_place(),
            space: String::new(),
            file_space: String::new(),
            is_in_library: false,
            aliases: HashMap::new(),
            parameters: Vec::new(),
            types: Vec::new(),
            type_ids: HashMap::new(),
            late_types: Vec::new(),
            local_types: HashSet::new(),
            functions: Vec::new(),
            function_ids: HashMap::new(),
            library_functions: HashSet::new(),
            called: Vec::new(),
            called_ids: HashMap::new(),
            paths: Vec::new(),
            variables: HashSet::new(),
            entries: HashMap::new(),
            body: Vec::new(),
            templates: Vec::new(),
            begins_with_template: false,
        };
    }

    fn script(&mut self, text: &str, first: Option<(&str, &str)>) -> Result<(), Refusal>
    {
        let words = self.preparation.text(text, 0)?;
        if let Some((name, text)) = first
        {
            let number = u32::try_from(self.preparation.files.len()).unwrap_or(u32::MAX);
            self.preparation.files.push(name.to_string());
            self.other_template(name, |preparation| return preparation.text(text, number).map(Some))?;
            self.begins_with_template = true;
        }
        for name in self.templates_run_by(&words)
        {
            if !self.templates.iter().any(|known| return known.name.eq_ignore_ascii_case(&name))
            {
                self.other_template(&name, |preparation| return preparation.file(&name, Place::default()))?;
            }
        }
        return self.read(words);
    }

    /// The names in `RunTemplate("BMP.bt")`. Only a name that is written there is known before the script runs.
    fn templates_run_by(&self, words: &[Token]) -> Vec<String>
    {
        let named = words.windows(3).filter_map(|words| {
            let [Token { word: Word::Name(called), .. }, Token { word: Word::Mark("("), .. }, Token { word: Word::Text(name), .. }] = words else
            {
                return None;
            };
            let name = String::from_utf8_lossy(name);
            return (self.preparation.names.text(*called) == "RunTemplate").then(|| return last_part(name.trim_end_matches('\0')).to_string());
        });
        return named.filter(|name| return !name.is_empty()).collect();
    }

    /// Reads a template that the script uses. One that nobody has is left out, and missed when it is run.
    fn other_template(&mut self, name: &str, words: impl FnOnce(&mut Preparation<'i>) -> Result<Option<Vec<Token>>, Refusal>) -> Result<(), Refusal>
    {
        // Its variables are placed in the file, and those of the script are not.
        self.preparation.dialect = Dialect::Template;
        let around = std::mem::take(&mut self.body);
        let read = match words(&mut self.preparation)
        {
            Ok(Some(words)) => self.read(words).map(|()| return true),
            Ok(None) => Ok(false),
            Err(refusal) => Err(refusal),
        };
        let body = std::mem::replace(&mut self.body, around);
        self.preparation.dialect = Dialect::Script;
        if read?
        {
            self.templates.push(OtherTemplate { name: last_part(name).to_string(), body });
        }
        return Ok(());
    }

    fn whole(&mut self, text: &str) -> Result<(), Refusal>
    {
        if self.dialect() == Dialect::Pattern
        {
            let number = u32::try_from(self.preparation.files.len()).unwrap_or(u32::MAX);
            self.preparation.files.push("the built-in library".to_string());
            let words = self.preparation.text(library::TYPES, number)?;
            self.read(words)?;
        }
        let words = self.preparation.text(text, 0)?;
        return self.read(words);
    }

    /// Reads `words` as statements that stand in no other, in the namespace of now.
    fn read(&mut self, words: Vec<Token>) -> Result<(), Refusal>
    {
        let tokens = std::mem::replace(&mut self.tokens, words);
        let at = std::mem::take(&mut self.at);
        let read = match self.dialect()
        {
            Dialect::Pattern => self.pattern_file(),
            Dialect::Template | Dialect::Script => self.template_file(),
        };
        self.tokens = tokens;
        self.at = at;
        return read;
    }

    fn dialect(&self) -> Dialect
    {
        return self.preparation.dialect;
    }

    /// Says no before the stack runs out on something like ten thousand brackets.
    fn check_nesting(&self) -> Result<(), Refusal>
    {
        if self.stack_start.abs_diff(stack_place()) > STACK_BYTES
        {
            return Err(Refusal::new(self.place(), "this is nested too deeply to be read"));
        }
        return Ok(());
    }

    /// `name` as it is called from outside of the namespace it stands in.
    fn full_name(&self, name: &str) -> String
    {
        return if self.space.is_empty() { name.to_string() } else { format!("{}::{name}", self.space) };
    }

    /// Makes room for a type before what is in it is read, so that it can speak of itself.
    fn announce(&mut self, name: &str, is_known_by_name: bool) -> TypeId
    {
        let full = self.full_name(name);
        let is_announced = |id: &TypeId| return self.declaration(*id).is_some_and(|known| return matches!(known.kind, TypeKind::Announced));
        if let Some(id) = self.type_ids.get(&full).copied().filter(is_announced).filter(|_| return is_known_by_name)
        {
            return id;
        }
        let id = TypeId(u32::try_from(self.types.len()).unwrap_or(u32::MAX));
        let label = self.preparation.names.of(&full);
        self.types.push(TypeDeclaration { name: label, parameters: Vec::new(), kind: TypeKind::Announced, attributes: Vec::new() });
        if is_known_by_name
        {
            self.type_ids.insert(full, id);
        }
        return id;
    }

    fn declaration(&self, id: TypeId) -> Option<&TypeDeclaration>
    {
        return usize::try_from(id.0).ok().and_then(|index| return self.types.get(index));
    }

    fn declaration_of(&mut self, id: TypeId) -> Option<&mut TypeDeclaration>
    {
        return usize::try_from(id.0).ok().and_then(|index| return self.types.get_mut(index));
    }

    /// The type of that name, seen from the namespace of now.
    fn known_type(&self, path: &str) -> Option<TypeBase>
    {
        let name = self.preparation.names.find(path);
        if let Some((name, is_value)) = self.parameters.iter().rev().find(|(own, _)| return Some(*own) == name)
        {
            return (!is_value).then_some(TypeBase::Parameter(*name));
        }
        let declared = || return linking::seen_from(&self.space, path).find_map(|full| return self.type_ids.get(&full)).map(|id| return TypeBase::Declared(*id));
        return match self.dialect()
        {
            Dialect::Pattern => known_types::of_patterns(path).or_else(declared).or_else(|| return known_types::of_library(path)),
            Dialect::Template | Dialect::Script => declared().or_else(|| return known_types::of_templates(path)),
        };
    }

    /// A type that is used before anybody said what it is.
    fn late_type(&mut self, path: String) -> TypeBase
    {
        self.late_types.push(Use { space: self.space.clone(), name: path });
        return TypeBase::Late(self.late_types.len().saturating_sub(1));
    }

    /// The number of a function that is called here, whatever it turns out to be.
    fn callee(&mut self, name: String) -> usize
    {
        let used = Use { space: self.space.clone(), name };
        if let Some(number) = self.called_ids.get(&used)
        {
            return *number;
        }
        let number = self.called.len();
        self.called.push(used.clone());
        self.called_ids.insert(used, number);
        return number;
    }

    fn refuse<Anything>(&self, message: impl Into<String>) -> Result<Anything, Refusal>
    {
        return Err(Refusal::new(self.place(), message));
    }

    fn place(&self) -> Place
    {
        return self.tokens.get(self.at).or_else(|| return self.tokens.last()).map_or_else(Place::default, |token| return token.place);
    }

    fn is_at_end(&self) -> bool
    {
        return *self.word() == Word::End;
    }
}
