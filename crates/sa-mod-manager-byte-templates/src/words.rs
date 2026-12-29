//! The words a template is made of. Both languages have the same ones: names, numbers,
//! texts, marks and the lines that begin with `#`.

pub(crate) mod literals;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::dialect::Dialect;
use crate::fault::Place;
use crate::names::{Name, Names};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Word
{
    Name(Name),
    Whole(i128),
    Real(f64),
    Text(Arc<[u8]>),
    Character(u32),
    Mark(&'static str),
    /// The rest of a line that begins with `#`.
    Directive(Arc<str>),
    /// What is no word at all, and why. Only a fault where something is read:
    /// what an `#ifdef` leaves out may hold anything.
    Bad(Arc<str>),
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token
{
    pub word: Word,
    pub place: Place,
}

/// The longer ones first, so that `>>=` is not read as `>` three times.
const MARKS: [&str; 53] = [
    "<<=", ">>=", "...", "::", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "^^", "+=", "-=", "*=", "/=", "%=",
    "&=", "|=", "^=", "{", "}", "(", ")", "[", "]", "<", ">", ";", ",", ":", "?", ".", "@", "$", "=", "+", "-", "*", "/", "%", "&",
    "|", "^", "~", "!", "\\", "`", "#",
];

struct Scanner<'t>
{
    text: &'t str,
    at: usize,
    line: u32,
    line_start: usize,
    file: u32,
    dialect: Dialect,
}

/// The words of `text`, with one that says that it ends.
pub(crate) fn scan(text: &str, dialect: Dialect, file: u32, names: &mut Names) -> Vec<Token>
{
    let text = text.trim_start_matches('\u{FEFF}');
    let mut scanner = Scanner { text, at: 0, line: 1, line_start: 0, file, dialect };
    let mut tokens = Vec::new();
    let mut last_line = 0;
    loop
    {
        scanner.skip_blank();
        let place = scanner.place();
        let is_first_of_line = place.line != last_line;
        last_line = place.line;
        let Some(word) = scanner.next_word(is_first_of_line, names) else
        {
            tokens.push(Token { word: Word::End, place });
            return tokens;
        };
        tokens.push(Token { word, place });
    }
}

impl<'t> Scanner<'t>
{
    fn rest(&self) -> &'t str
    {
        return self.text.get(self.at..).unwrap_or_default();
    }

    fn place(&self) -> Place
    {
        let column = self.at.saturating_sub(self.line_start).saturating_add(1);
        return Place { line: self.line, column: u32::try_from(column).unwrap_or(u32::MAX), file: self.file };
    }

    fn take(&mut self, length: usize) -> &'t str
    {
        let from = self.at;
        self.at = self.at.saturating_add(length).min(self.text.len());
        let taken = self.text.get(from..self.at).unwrap_or_default();
        for (index, _) in taken.match_indices('\n')
        {
            self.line = self.line.saturating_add(1);
            self.line_start = from.saturating_add(index).saturating_add(1);
        }
        return taken;
    }

    /// Past spaces and comments.
    fn skip_blank(&mut self)
    {
        loop
        {
            let rest = self.rest();
            let blank = rest.len().saturating_sub(rest.trim_start().len());
            let length = match rest
            {
                _ if blank > 0 => blank,
                _ if rest.starts_with("//") => rest.find('\n').unwrap_or(rest.len()),
                _ if rest.starts_with("/*") => rest.find("*/").map_or(rest.len(), |end| return end.saturating_add(2)),
                // What an editor or a wrong encoding left between the words.
                _ if rest.starts_with(['\u{FEFF}', '\u{FFFD}']) => 3,
                // A template only has letters of ASCII outside of its texts.
                _ if self.dialect == Dialect::Template && !rest.is_empty() && !rest.starts_with(|first: char| return first.is_ascii()) => {
                    rest.chars().next().map_or(1, char::len_utf8)
                }
                // A line may go on in the next one.
                _ if rest.starts_with('\\') && rest.get(1..).is_some_and(|next| return next.trim_start_matches([' ', '\t', '\r']).starts_with('\n')) => 1,
                _ => return,
            };
            self.take(length);
        }
    }

    fn next_word(&mut self, is_first_of_line: bool, names: &mut Names) -> Option<Word>
    {
        let rest = self.rest();
        let first = rest.chars().next()?;
        if first == '#' && is_first_of_line
        {
            return Some(self.directive());
        }
        if matches!(rest.get(..2), Some("L\"" | "L'"))
        {
            self.take(1);
            return self.next_word(false, names);
        }
        if first.is_ascii_digit() || (first == '.' && rest.chars().nth(1).is_some_and(|next| return next.is_ascii_digit()))
        {
            let (word, length) = literals::number(rest, self.dialect);
            self.take(length);
            return Some(word);
        }
        if first.is_alphabetic() || first == '_'
        {
            let is_ascii = self.dialect == Dialect::Template;
            let belongs = |character: char| return character == '_' || if is_ascii { character.is_ascii_alphanumeric() } else { character.is_alphanumeric() };
            let length = rest.find(|character: char| return !belongs(character)).unwrap_or(rest.len());
            return Some(Word::Name(names.of(self.take(length))));
        }
        if matches!(first, '"' | '\'')
        {
            let (word, length) = literals::quoted(rest, first, self.dialect);
            self.take(length);
            return Some(word);
        }
        // `$name` is only the name in a template, and `$` a place in a pattern.
        if first == '$' && self.dialect == Dialect::Template && rest.chars().nth(1).is_some_and(|next| return next.is_alphabetic() || next == '_')
        {
            self.take(1);
            return self.next_word(false, names);
        }
        if let Some(mark) = MARKS.into_iter().find(|mark| return rest.starts_with(mark))
        {
            self.take(mark.len());
            return Some(Word::Mark(mark));
        }
        self.take(first.len_utf8());
        return Some(Word::Bad(Arc::from(format!("`{first}` means nothing in this language"))));
    }

    /// The line after its `#`, without a comment, and with the lines a `\` ties to it.
    fn directive(&mut self) -> Word
    {
        self.take(1);
        let mut line = String::new();
        loop
        {
            let rest = self.rest();
            let taken = self.take(rest.find('\n').unwrap_or(rest.len())).trim_end();
            let is_tied = taken.ends_with('\\');
            line.push_str(taken.trim_end_matches('\\'));
            if !is_tied || self.rest().is_empty()
            {
                return Word::Directive(Arc::from(without_comment(&line)));
            }
            self.take(1);
            line.push(' ');
        }
    }
}

/// A line up to its comment. `//` in a text or in an address is none.
fn without_comment(line: &str) -> &str
{
    let mut is_quoted = false;
    let mut before = ' ';
    for (index, character) in line.char_indices()
    {
        let rest = line.get(index..).unwrap_or_default();
        let begins = rest.starts_with("//") || rest.starts_with("/*");
        if begins && !is_quoted && before.is_whitespace()
        {
            return line.get(..index).unwrap_or_default().trim();
        }
        if character == '"' && before != '\\'
        {
            is_quoted = !is_quoted;
        }
        before = character;
    }
    return line.trim();
}
