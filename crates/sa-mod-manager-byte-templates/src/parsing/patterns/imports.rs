//! Other files that a pattern asks for, and the names they stand under.

use super::{Context, Parser};
use crate::fault::Refusal;
use crate::preparation::is_of_common_library;
use crate::syntax::{Group, TypeKind};
use crate::words::{Token, Word};
use sa_mod_manager_byte_editing::values::Endian;

impl Parser<'_>
{
    /// `import std.mem;`, `import a.b as c;`, or a path in quotes where it was an `#include`.
    /// `import * from a.b as Name;` makes a type of the whole file.
    pub(super) fn import(&mut self) -> Result<(), Refusal>
    {
        let place = self.place();
        self.advance();
        let is_type = self.take_mark("*");
        if is_type && !self.take_word("from")
        {
            return self.refuse(format!("expected `from` here, but found {}", self.found()));
        }
        let mut names: Vec<String> = Vec::new();
        if let Word::Text(path) = self.word().clone()
        {
            self.advance();
            names.push(String::from_utf8_lossy(&path).trim_end_matches(".pat").to_string());
        }
        else
        {
            loop
            {
                let name = self.expect_name("the name of what is imported")?;
                names.push(self.text_of(name).to_string());
                if !self.take_mark(".")
                {
                    break;
                }
            }
        }
        let mut own_name = None;
        if self.take_word("as")
        {
            let alias = self.expect_name("another name for it")?;
            let alias = self.text_of(alias).to_string();
            if is_type
            {
                own_name = Some(alias);
            }
            else
            {
                self.aliases.insert(alias, names.join("::"));
            }
        }
        self.expect_mark(";")?;
        let path = names.join("/");
        // What the file says about itself is not said about the one that asks for it.
        let pragmas = own_name.is_some().then(|| return std::mem::take(&mut self.preparation.pragmas));
        let words = match self.preparation.file(&format!("{path}.pat"), place)?
        {
            Some(words) => Some(words),
            None => self.preparation.file(&format!("{path}.hexpat"), place)?,
        };
        let endian = self.preparation.pragmas.endian.unwrap_or_default();
        if let Some(pragmas) = pragmas
        {
            self.preparation.pragmas = pragmas;
        }
        return match (words, own_name)
        {
            (Some(words), Some(name)) => self.imported_as_type(&name, endian, words),
            (Some(words), None) => self.imported(&path, words),
            _ if is_of_common_library(&format!("{path}/")) => Ok(()),
            _ => Err(Refusal::new(place, format!("the file `{path}.pat` that is imported here is not there"))),
        };
    }

    /// Everything that a file places becomes a member, and its types stand in a namespace of
    /// their own, since two files often have a type `Header`.
    fn imported_as_type(&mut self, name: &str, endian: Endian, words: Vec<Token>) -> Result<(), Refusal>
    {
        let inner = self.full_name(name);
        let id = self.announce(name, true);
        let body = std::mem::take(&mut self.body);
        let read = self.read_apart(inner, words);
        let own = std::mem::replace(&mut self.body, body);
        if let Some(declaration) = self.declaration_of(id)
        {
            declaration.kind = TypeKind::Group(Group { is_union: false, parents: Vec::new(), takes: Vec::new(), body: own, file: Some(endian) });
        }
        return read;
    }

    /// Reads a file in the namespace `space`, whatever stands around the place that asks for it.
    fn read_apart(&mut self, space: String, words: Vec<Token>) -> Result<(), Refusal>
    {
        let file_space = std::mem::replace(&mut self.file_space, space.clone());
        let around = std::mem::replace(&mut self.space, space);
        let context = std::mem::replace(&mut self.context, Context::Top);
        let read = self.read(words);
        self.file_space = file_space;
        self.space = around;
        self.context = context;
        return read;
    }

    fn imported(&mut self, path: &str, words: Vec<Token>) -> Result<(), Refusal>
    {
        let is_library = is_of_common_library(&format!("{path}/"));
        let was_in_library = std::mem::replace(&mut self.is_in_library, is_library);
        let read = self.read_apart(String::new(), words);
        self.is_in_library = was_in_library;
        if read.is_err() && is_library
        {
            // What the library offers is built in, so a file of it that asks too much is left out.
            self.parameters.clear();
            self.is_in_angles = false;
            self.is_half = false;
            return Ok(());
        }
        return read;
    }

    pub(super) fn namespace(&mut self) -> Result<(), Refusal>
    {
        self.advance();
        if self.is_word("auto") && matches!(self.ahead(1), Word::Name(_))
        {
            self.advance();
        }
        let Some((path, words)) = self.path_ahead() else
        {
            return self.refuse("expected the name of the namespace here");
        };
        self.skip(words);
        self.expect_mark("{")?;
        let inner = self.full_name(&path);
        let around = std::mem::replace(&mut self.space, inner);
        let read = self.pattern_file();
        self.space = around;
        read?;
        self.expect_mark("}")?;
        self.take_mark(";");
        return Ok(());
    }
}
