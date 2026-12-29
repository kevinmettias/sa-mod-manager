//! What happens to the words of a template before they are read: other files are put where
//! they are asked for, names stand for what `#define` gave them, and what an `#ifdef`
//! leaves out is gone.

mod pragmas;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub(crate) use self::pragmas::Pragmas;

use crate::dialect::{Dialect, Includes};
use crate::fault::{Place, Refusal};
use crate::names::{Name, Names};
use crate::words::{self, Token, Word};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Files that ask for files, one in the other.
const MOST_NESTED: usize = 32;
const MOST_FILES: usize = 400;
/// Every word of every file and of everything `#define` put in.
const MOST_WORDS: usize = 4_000_000;

/// What an `#ifdef` began.
struct Condition
{
    is_kept: bool,
    /// Whether one of its branches was kept already.
    was_kept: bool,
}

pub(crate) struct Preparation<'i>
{
    includes: &'i dyn Includes,
    pub dialect: Dialect,
    pub names: Names,
    pub files: Vec<String>,
    pub pragmas: Pragmas,
    defined: HashMap<Name, Arc<[Token]>>,
    /// Files that want to be read only once, and were.
    once: HashSet<String>,
    nested: usize,
    words: usize,
}

impl<'i> Preparation<'i>
{
    pub fn new(dialect: Dialect, includes: &'i dyn Includes) -> Self
    {
        let mut names = Names::default();
        // Templates ask for these to tell which program runs them.
        let known = ["_010EDITOR", "_010_WIN", "_010_64BIT", "__IMHEX__"].map(|name| return (names.of(name), Arc::from([])));
        return Self {
            includes,
            dialect,
            names,
            files: vec![String::new()],
            pragmas: Pragmas::default(),
            defined: HashMap::from(known),
            once: HashSet::new(),
            nested: 0,
            words: 0,
        };
    }

    /// The words of a file that is asked for by its path, or nothing when nobody knows it.
    /// A file that was read already and wants to be read once has no words.
    pub fn file(&mut self, path: &str, place: Place) -> Result<Option<Vec<Token>>, Refusal>
    {
        if self.once.contains(path)
        {
            return Ok(Some(Vec::new()));
        }
        let Some(text) = self.includes.text_of(path) else
        {
            return Ok(None);
        };
        if self.nested >= MOST_NESTED || self.files.len() >= MOST_FILES
        {
            return Err(Refusal::new(place, format!("`{path}` is one file too many; the files ask for each other without an end")));
        }
        let number = u32::try_from(self.files.len()).unwrap_or(u32::MAX);
        self.files.push(path.to_string());
        self.nested = self.nested.saturating_add(1);
        let words = self.text(&text, number);
        self.nested = self.nested.saturating_sub(1);
        return words.map(Some);
    }

    /// The words of `text`, ready to be read, with one at the end that says so.
    pub fn text(&mut self, text: &str, file: u32) -> Result<Vec<Token>, Refusal>
    {
        let mut ready = Vec::new();
        let mut conditions: Vec<Condition> = Vec::new();
        for token in words::scan(&with_plain_line_ends(text), self.dialect, file, &mut self.names)
        {
            let is_kept = conditions.last().is_none_or(|condition| return condition.is_kept);
            if let Word::Directive(line) = &token.word
            {
                self.directive(line, token.place, &mut conditions, &mut ready)?;
            }
            else if let (Word::Bad(message), true) = (&token.word, is_kept)
            {
                return Err(Refusal::new(token.place, &**message));
            }
            else if token.word == Word::End
            {
                ready.push(token);
            }
            else if is_kept
            {
                self.give(token, &mut Vec::new(), &mut ready)?;
            }
        }
        return Ok(ready);
    }

    /// Hands a word on, or what it was defined as.
    fn give(&mut self, token: Token, inside: &mut Vec<Name>, ready: &mut Vec<Token>) -> Result<(), Refusal>
    {
        self.words = self.words.saturating_add(1);
        if self.words > MOST_WORDS
        {
            return Err(Refusal::new(token.place, format!("the template has more than {MOST_WORDS} words")));
        }
        let meaning = match &token.word
        {
            Word::Name(name) if !inside.contains(name) && inside.len() < MOST_NESTED => self.defined.get(name).map(|meaning| return (*name, Arc::clone(meaning))),
            _ => None,
        };
        let Some((name, meaning)) = meaning else
        {
            ready.push(token);
            return Ok(());
        };
        inside.push(name);
        for word in meaning.iter()
        {
            if let Word::Bad(message) = &word.word
            {
                return Err(Refusal::new(token.place, &**message));
            }
            self.give(Token { word: word.word.clone(), place: token.place }, inside, ready)?;
        }
        inside.pop();
        return Ok(());
    }

    fn directive(&mut self, line: &str, place: Place, conditions: &mut Vec<Condition>, ready: &mut Vec<Token>) -> Result<(), Refusal>
    {
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        let is_kept = conditions.last().is_none_or(|condition| return condition.is_kept);
        let is_outer_kept = conditions.len().checked_sub(2).and_then(|outer| return conditions.get(outer)).is_none_or(|outer| return outer.is_kept);
        match word
        {
            "ifdef" | "ifndef" | "if" => {
                let holds = is_kept && self.holds(word, rest);
                conditions.push(Condition { is_kept: holds, was_kept: holds });
                return Ok(());
            }
            "else" | "elif" | "elifdef" | "elifndef" => {
                let holds = word == "else" || self.holds(word.trim_start_matches("el"), rest);
                let Some(condition) = conditions.last_mut() else
                {
                    return Err(Refusal::new(place, format!("`#{word}` stands here without an `#ifdef` before it")));
                };
                condition.is_kept = is_outer_kept && holds && !condition.was_kept;
                condition.was_kept |= condition.is_kept;
                return Ok(());
            }
            "endif" => {
                let ended = conditions.pop().map(drop);
                return ended.ok_or_else(|| return Refusal::new(place, "`#endif` stands here without an `#ifdef` before it"));
            }
            _ if !is_kept => return Ok(()),
            _ => {}
        }
        match word
        {
            "define" => self.define(rest, place),
            "undef" => {
                let name = self.names.of(rest);
                self.defined.remove(&name);
            }
            "include" => return self.include(rest, place, ready),
            "pragma" => {
                if rest == "once"
                {
                    let file = usize::try_from(place.file).ok().and_then(|number| return self.files.get(number));
                    self.once.extend(file.cloned());
                }
                return self.pragmas.take(rest).map_err(|message| return Refusal::new(place, message));
            }
            "error" => return Err(Refusal::new(place, rest.trim_matches('"'))),
            // What other programs want to know is no concern of this one.
            _ => {}
        }
        return Ok(());
    }

    /// Whether the condition of an `#ifdef`, `#ifndef` or `#if` is met.
    fn holds(&self, word: &str, rest: &str) -> bool
    {
        let is_known = |name: &str| return self.names.find(name.trim()).is_some_and(|name| return self.defined.contains_key(&name));
        return match word
        {
            "ifdef" => is_known(rest),
            "ifndef" => !is_known(rest),
            _ => {
                let (is_wanted, rest) = rest.strip_prefix('!').map_or((true, rest), |rest| return (false, rest.trim()));
                let name = rest.strip_prefix("defined").map(|name| return name.trim().trim_matches(['(', ')']));
                let holds = name.map_or_else(|| return rest != "0" && !rest.is_empty(), is_known);
                holds == is_wanted
            }
        };
    }

    fn define(&mut self, rest: &str, place: Place)
    {
        let length = rest.find(|character: char| return !character.is_alphanumeric() && character != '_').unwrap_or(rest.len());
        let (name, meaning) = rest.split_at_checked(length).unwrap_or((rest, ""));
        let name = self.names.of(name);
        let words = if meaning.starts_with('(')
        {
            vec![Token { word: Word::Bad(Arc::from("a `#define` that takes arguments is not known here; a function does the same")), place }]
        }
        else
        {
            words::scan(meaning, self.dialect, place.file, &mut self.names)
        };
        let meaning: Vec<Token> = words.into_iter().filter(|token| return token.word != Word::End).collect();
        self.defined.insert(name, Arc::from(meaning));
    }

    fn include(&mut self, rest: &str, place: Place, ready: &mut Vec<Token>) -> Result<(), Refusal>
    {
        let path = rest.trim_matches(['<', '>', '"', ';', ' ']).replace('\\', "/");
        if self.dialect == Dialect::Pattern && is_of_common_library(&path)
        {
            // Read later and apart, since what it offers is there without it as well.
            for word in [Word::Name(self.names.of("import")), Word::Text(Arc::from(path.as_bytes())), Word::Mark(";")]
            {
                ready.push(Token { word, place });
            }
            return Ok(());
        }
        let Some(words) = self.file(&path, place)? else
        {
            return Err(Refusal::new(place, format!("the file `{path}` that is asked for here is not there")));
        };
        ready.extend(words.into_iter().filter(|token| return token.word != Word::End));
        return Ok(());
    }
}

/// Whether a path is one of the library that everybody has, of which the common things are built in.
/// `text` with a `\n` at the end of each line, where some old programs only write a `\r`.
fn with_plain_line_ends(text: &str) -> Cow<'_, str>
{
    let is_alone = |(index, _): (usize, &str)| return !text.get(index.saturating_add(1)..).unwrap_or_default().starts_with('\n');
    return if text.match_indices('\r').any(is_alone) { Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(text) };
}

pub(crate) fn is_of_common_library(path: &str) -> bool
{
    return ["std/", "type/", "hex/", "auto/"].iter().any(|folder| return path.starts_with(folder)) || matches!(path, "std.pat" | "type.pat");
}
