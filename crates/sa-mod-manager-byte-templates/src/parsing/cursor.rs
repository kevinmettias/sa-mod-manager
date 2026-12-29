//! Going through the words one after the other.

use super::Parser;
use crate::fault::Refusal;
use crate::names::Name;
use crate::words::Word;

impl Parser<'_>
{
    pub(super) fn word(&self) -> &Word
    {
        return self.ahead(0);
    }

    /// The word that is `count` words further on.
    pub(super) fn ahead(&self, count: usize) -> &Word
    {
        if self.is_half && count == 0
        {
            return &Word::Mark(">");
        }
        return self.tokens.get(self.at.saturating_add(count)).map_or(&Word::End, |token| return &token.word);
    }

    pub(super) fn advance(&mut self)
    {
        self.is_half = false;
        self.at = self.at.saturating_add(1).min(self.tokens.len());
    }

    pub(super) fn is_mark(&self, mark: &str) -> bool
    {
        return matches!(self.word(), Word::Mark(found) if *found == mark);
    }

    pub(super) fn is_mark_ahead(&self, count: usize, mark: &str) -> bool
    {
        return matches!(self.ahead(count), Word::Mark(found) if *found == mark);
    }

    pub(super) fn take_mark(&mut self, mark: &str) -> bool
    {
        let is_there = self.is_mark(mark);
        if is_there
        {
            self.advance();
        }
        return is_there;
    }

    /// Takes a `>` that closes a list, which may be the first half of a `>>`.
    pub(super) fn take_closing_angle(&mut self) -> bool
    {
        if !self.is_half && self.is_mark(">>")
        {
            self.is_half = true;
            return true;
        }
        return self.take_mark(">");
    }

    pub(super) fn expect_mark(&mut self, mark: &str) -> Result<(), Refusal>
    {
        if self.take_mark(mark)
        {
            return Ok(());
        }
        return self.refuse(format!("expected `{mark}` here, but found {}", self.found()));
    }

    pub(super) fn expect_closing_angle(&mut self) -> Result<(), Refusal>
    {
        if self.take_closing_angle()
        {
            return Ok(());
        }
        return self.refuse(format!("expected `>` here, but found {}", self.found()));
    }

    /// Whether the word `count` words further on is this one.
    pub(super) fn is_word_ahead(&self, count: usize, text: &str) -> bool
    {
        return matches!(self.ahead(count), Word::Name(name) if self.preparation.names.text(*name) == text);
    }

    pub(super) fn is_word(&self, text: &str) -> bool
    {
        return self.is_word_ahead(0, text);
    }

    pub(super) fn take_word(&mut self, text: &str) -> bool
    {
        let is_there = self.is_word(text);
        if is_there
        {
            self.advance();
        }
        return is_there;
    }

    /// The name that stands here, whatever it means.
    pub(super) fn name_here(&self) -> Option<Name>
    {
        return if let Word::Name(name) = self.word() { Some(*name) } else { None };
    }

    pub(super) fn text_here(&self) -> &str
    {
        return self.name_here().map_or("", |name| return self.preparation.names.text(name));
    }

    pub(super) fn expect_name(&mut self, what: &str) -> Result<Name, Refusal>
    {
        let Some(name) = self.name_here() else
        {
            return self.refuse(format!("expected {what} here, but found {}", self.found()));
        };
        self.advance();
        return Ok(name);
    }

    pub(super) fn text_of(&self, name: Name) -> &str
    {
        return self.preparation.names.text(name);
    }

    /// The word that stands here, as a fault speaks of it.
    pub(super) fn found(&self) -> String
    {
        return match self.word()
        {
            Word::Name(name) => format!("`{}`", self.preparation.names.text(*name)),
            Word::Whole(number) => format!("the number {number}"),
            Word::Real(number) => format!("the number {number}"),
            Word::Text(text) => format!("the text \"{}\"", String::from_utf8_lossy(text)),
            Word::Character(code) => format!("the character '{}'", char::from_u32(*code).unwrap_or(char::REPLACEMENT_CHARACTER)),
            Word::Mark(mark) => format!("`{mark}`"),
            Word::Directive(_) => "a line with `#`".to_string(),
            Word::Bad(message) => message.to_string(),
            Word::End => "the end of the template".to_string(),
        };
    }

    /// The path `a::b::c` that stands here, and how many words it is.
    pub(super) fn path_ahead(&self) -> Option<(String, usize)>
    {
        let Word::Name(first) = self.word() else
        {
            return None;
        };
        let first = self.preparation.names.text(*first);
        let mut path = first.to_string();
        let mut words = 1_usize;
        while let (true, Word::Name(next)) = (self.is_mark_ahead(words, "::"), self.ahead(words.saturating_add(1)))
        {
            if words == 1
            {
                if let Some(meaning) = self.aliases.get(first)
                {
                    path.clone_from(meaning);
                }
            }
            path.push_str("::");
            path.push_str(self.preparation.names.text(*next));
            words = words.saturating_add(2);
        }
        return Some((path, words));
    }

    pub(super) fn skip(&mut self, words: usize)
    {
        for _ in 0..words
        {
            self.advance();
        }
    }
}
