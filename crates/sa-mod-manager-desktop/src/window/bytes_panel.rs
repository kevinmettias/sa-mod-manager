//! What the Bytes page has open: a file as bytes, where the cursor is in it, what is marked, and what the
//! lists beside it show.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use crate::byte_editing::digest::{DigestKind, digests};
use crate::byte_editing::records::KnownList;
use crate::byte_editing::search::{Expression, Match, Query, SearchOptions, find_all};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::text_table::TextTable;
use crate::byte_editing::values::{ValueKind, parse_place};
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::prelude::AppError;
use crate::workspace::byte_files::{ByteFile, ByteNote, KeptEdits, NotedList, UnpackedFrom, named_lists, noted_lists, notes_of, put_part_back, read_text_table, take_back_edit};

mod checksum_search;
mod code_names;
mod comparing;
mod following;
mod following_saves;
mod inner_files;
mod many_files;
mod named_comparison;
mod marked_part;
mod notes;
mod offered_files;
mod overview;
mod own_letters;
mod picture;
mod rows;
mod script_run;
mod template_run;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub(crate) use self::checksum_search::ChecksumSearch;
pub(crate) use self::code_names::CodeOfFile;
pub(crate) use self::comparing::ComparedFile;
pub(crate) use self::following::ValueFollowing;
pub(crate) use self::following_saves::FollowedSaves;
pub(crate) use self::inner_files::{InnerFilesOfFile, Preview};
pub(crate) use self::many_files::{ManyRow, SearchOfMany};
pub(crate) use self::marked_part::MarkedPart;
pub(crate) use self::named_comparison::NamedComparison;
pub(crate) use self::notes::{NoteDraft, TextsOfFile};
pub(crate) use self::offered_files::{Offered, OfferedFiles};
pub(crate) use self::overview::{SurveyOfFile, SurveyedFile};
pub(crate) use self::own_letters::LetterSearch;
pub(crate) use self::picture::{PictureOfFile, WIDEST_PICTURE};
pub(crate) use self::rows::RowsOfFile;
pub(crate) use self::script_run::{ScriptResult, ScriptsOfFile};
pub(crate) use self::template_run::{TemplateRow, TemplatesOfFile};

/// The bytes in a line of the view.
pub(crate) const COLUMNS: u64 = 16;

const MOST_FOUND: usize = 10_000;
const MOST_DIFFERENCES: usize = 10_000;

/// What stands beside the bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BytesSide
{
    /// What the bytes at the cursor are as numbers and texts.
    #[default]
    Values,
    /// The names a package has for the places of a save.
    Fields,
    Found,
    Code,
    /// The places at which another file differs.
    Compared,
    Checksums,
    /// The fields that a template finds.
    Template,
    /// What a script changes.
    Script,
    /// What a person noted about places.
    Notes,
    /// The runs of letters in it.
    Texts,
    /// The files that stand inside of it.
    Inside,
    /// Where a value is kept that is known in several files.
    Following,
    /// The list of equal records around the cursor.
    Rows,
    /// How full it is.
    Overview,
    /// The bytes as dots of a picture.
    Picture,
    /// What is marked, to be changed as a whole.
    Change,
}

/// Which of the two halves of a line is typed into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TypedInto
{
    #[default]
    Hex,
    Text,
}

/// The open file.
pub(crate) struct OpenBytes
{
    pub(crate) file: ByteFile,
    /// By their place.
    pub(crate) fields: Vec<AnnotatedField>,
    /// The lists that the names of the fields speak of, and those that the person described.
    pub(crate) lists: Vec<KnownList>,
    pub(crate) noted: Vec<NotedList>,
    /// By their place too.
    pub(crate) notes: Vec<ByteNote>,
    pub(crate) compared: Option<ComparedFile>,
    pub(crate) checksums: Vec<(DigestKind, String)>,
    /// It is a part of another file, unpacked, and goes back into it when it is written.
    pub(crate) from: Option<UnpackedFrom>,
}

/// The state of the page.
#[derive(Default)]
pub(crate) struct BytesPanelState
{
    pub(crate) open: Option<OpenBytes>,
    pub(crate) cursor: u64,
    /// The other end of what is marked; the cursor itself while nothing is.
    pub(crate) anchor: u64,
    /// The first of the two digits of a byte, once it is typed.
    pub(crate) half: Option<u8>,
    pub(crate) into: TypedInto,
    /// Typing puts bytes in between instead of writing over the ones that are there.
    pub(crate) is_inserting: bool,
    pub(crate) first_row: u64,
    /// The cursor went somewhere the view has to follow.
    pub(crate) follows_cursor: bool,
    pub(crate) side: BytesSide,
    pub(crate) is_big_endian: bool,
    pub(crate) goto: String,
    pub(crate) search: String,
    /// A kind as [`ValueKind::parse`] reads it.
    pub(crate) search_kind: String,
    pub(crate) found: Vec<Match>,
    pub(crate) field_search: String,
    pub(crate) wants_search: bool,
    pub(crate) templates: TemplatesOfFile,
    pub(crate) scripts: ScriptsOfFile,
    pub(crate) many: SearchOfMany,
    pub(crate) picture: PictureOfFile,
    pub(crate) code: CodeOfFile,
    /// The letters of a game that has its own, and what their file is called.
    pub(crate) table: Option<(String, Arc<TextTable>)>,
    pub(crate) letters: Option<LetterSearch>,
    pub(crate) part: MarkedPart,
    /// A file that a line of the page leads to, to be opened when the page is drawn.
    pub(crate) wants_open: Option<PathBuf>,
    /// The note that is being typed.
    pub(crate) note: NoteDraft,
    pub(crate) texts: TextsOfFile,
    pub(crate) inner: InnerFilesOfFile,
    pub(crate) checksum: ChecksumSearch,
    pub(crate) following: ValueFollowing,
    pub(crate) rows: RowsOfFile,
    /// The saves of a game that are followed, as long as one of them is open.
    pub(crate) saves: Option<FollowedSaves>,
    /// Bytes that were put in or taken out are looked for when another file is compared.
    pub(crate) finds_moves: bool,
    /// The files that are offered while none is open.
    pub(crate) offered: OfferedFiles,
    pub(crate) named: NamedComparison,
    pub(crate) survey: SurveyOfFile,
    /// Closing or opening another file waits for an answer, because something is not written.
    pub(crate) waits_with: Option<Option<PathBuf>>,
}

impl BytesPanelState
{
    pub(crate) fn has_unwritten(&self) -> bool
    {
        return self.open.as_ref().is_some_and(|open| return open.file.document.is_changed());
    }

    /// Open a file in place of the one that is open.
    pub(crate) fn open(&mut self, path: &Path) -> Result<(), AppError>
    {
        let file = ByteFile::open(path)?;
        let (fields, lists) = places_and_lists(&file);
        let (notes, noted) = (notes_of(path)?, noted_lists(path)?);
        let side = if fields.is_empty() && self.side == BytesSide::Fields { BytesSide::Values } else { self.side };
        *self = Self {
            open: Some(OpenBytes { file, fields, lists, noted, notes, compared: None, checksums: Vec::new(), from: None }),
            side,
            is_big_endian: self.is_big_endian,
            search_kind: std::mem::take(&mut self.search_kind),
            search: std::mem::take(&mut self.search),
            many: std::mem::take(&mut self.many),
            table: self.table.take(),
            ..Self::default()
        };
        if let Some((at, length)) = self.many.place_in(path)
        {
            self.go_to(at, length);
        }
        return Ok(());
    }

    pub(crate) fn close(&mut self)
    {
        *self = Self::default();
    }

    /// What is marked, the byte at the cursor at the least.
    pub(crate) fn marked(&self) -> std::ops::Range<u64>
    {
        let end = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        let (from, to) = (self.cursor.min(self.anchor), self.cursor.max(self.anchor));
        return from.min(end)..to.saturating_add(1).min(end);
    }

    /// Put the cursor at a place, and mark `length` bytes from there on.
    pub(crate) fn go_to(&mut self, at: u64, length: u64)
    {
        let last = self.open.as_ref().map_or(0, |open| return open.file.document.end().saturating_sub(1));
        self.cursor = at.min(last);
        self.anchor = at.saturating_add(length.saturating_sub(1)).min(last);
        self.half = None;
        self.follows_cursor = true;
    }

    /// Move the cursor by so many bytes. `is_marking` leaves the other end where it is.
    pub(crate) fn step(&mut self, by: i64, is_marking: bool)
    {
        let last = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        // Bytes can be put behind the last one, but nothing is written over there.
        let last = if self.is_inserting { last } else { last.saturating_sub(1) };
        self.cursor = self.cursor.saturating_add_signed(by).min(last);
        if !is_marking
        {
            self.anchor = self.cursor;
        }
        self.half = None;
        self.follows_cursor = true;
    }

    /// Go where the text says: a place, or `+` and `-` so many bytes from here.
    pub(crate) fn go_where_asked(&mut self) -> Result<(), AppError>
    {
        let text = self.goto.trim().to_string();
        let far = |digits: &str| return parse_hex_place(digits).map_err(AppError::Usage);
        let at = if let Some(on) = text.strip_prefix('+')
        {
            self.cursor.saturating_add(far(on)?)
        }
        else if let Some(back) = text.strip_prefix('-')
        {
            self.cursor.saturating_sub(far(back)?)
        }
        else
        {
            far(&text)?
        };
        let end = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        if at >= end
        {
            return Err(AppError::Usage(format!("{at:X} is behind the end of the file, {end:X}")));
        }
        self.go_to(at, 1);
        return Ok(());
    }

    /// Write one byte at the cursor, over the one that is there or in between, and go on.
    pub(crate) fn type_byte(&mut self, byte: u8) -> Result<(), AppError>
    {
        let (at, is_inserting) = (self.cursor, self.is_inserting);
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        let document = &mut open.file.document;
        let done = if is_inserting { document.insert(at, &[byte]) } else { document.overwrite(at, &[byte]) };
        done.map_err(AppError::Usage)?;
        self.step(1, false);
        return Ok(());
    }

    /// Take one hex digit: the first of a byte is written at once, so that it is seen, and the second completes it.
    pub(crate) fn type_digit(&mut self, digit: u8) -> Result<(), AppError>
    {
        let (at, is_inserting) = (self.cursor, self.is_inserting);
        let first = self.half.take();
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        let document = &mut open.file.document;
        let Some(first) = first else
        {
            let low = if is_inserting { 0 } else { document.bytes(at, 1).and_then(|bytes| return bytes.first().copied()).unwrap_or(0) & 0x0F };
            let byte = digit << 4 | low;
            let done = if is_inserting { document.insert(at, &[byte]) } else { document.overwrite(at, &[byte]) };
            done.map_err(AppError::Usage)?;
            self.anchor = at;
            self.half = Some(digit);
            return Ok(());
        };
        document.overwrite(at, &[first << 4 | digit]).map_err(AppError::Usage)?;
        self.step(1, false);
        return Ok(());
    }

    /// Take the marked bytes out. Only while bytes are put in between, so that no slip moves the rest of a file.
    pub(crate) fn remove_marked(&mut self) -> Result<(), AppError>
    {
        let marked = self.marked();
        if !self.is_inserting || marked.is_empty()
        {
            return Ok(());
        }
        let at = marked.start;
        if let Some(open) = &mut self.open
        {
            open.file.document.remove(marked).map_err(AppError::Usage)?;
        }
        self.cursor = at;
        self.anchor = at;
        self.follows_cursor = true;
        return Ok(());
    }

    /// Write `bytes` from the cursor on, as one change.
    pub(crate) fn put(&mut self, bytes: &[u8]) -> Result<(), AppError>
    {
        let (at, is_inserting) = (self.marked().start, self.is_inserting);
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        let document = &mut open.file.document;
        let done = if is_inserting { document.insert(at, bytes) } else { document.overwrite(at, bytes) };
        done.map_err(AppError::Usage)?;
        self.go_to(at, u64::try_from(bytes.len()).unwrap_or(1));
        return Ok(());
    }

    pub(crate) fn undo(&mut self)
    {
        let at = self.open.as_mut().and_then(|open| return open.file.document.undo());
        self.go_back_to(at);
    }

    pub(crate) fn redo(&mut self)
    {
        let at = self.open.as_mut().and_then(|open| return open.file.document.redo());
        self.go_back_to(at);
    }

    fn go_back_to(&mut self, at: Option<u64>)
    {
        if let Some(at) = at
        {
            self.go_to(at, 1);
        }
    }

    /// Read the letters of the text half with a table from now on.
    pub(crate) fn use_table(&mut self, path: &Path) -> Result<(), AppError>
    {
        let table = read_text_table(path)?;
        self.table = Some((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), Arc::new(table)));
        return Ok(());
    }

    fn query(&self) -> Result<Query, AppError>
    {
        let kind = if self.search_kind.is_empty() { "hex" } else { self.search_kind.as_str() };
        if let ("text", Some((_, table))) = (kind, &self.table)
        {
            return table.query(&self.search).map_err(AppError::Usage);
        }
        if kind == "regex"
        {
            return Expression::parse(&self.search, false).map(Query::Expression).map_err(AppError::Usage);
        }
        let query = match ValueKind::parse(kind).map_err(AppError::Usage)?
        {
            ValueKind::Text(kind) => Query::text_in_any_case(kind, &self.search),
            kind => Query::of(kind, &self.search),
        };
        return query.map_err(AppError::Usage);
    }

    /// Find every place of what is asked for, and go to the first behind the cursor.
    pub(crate) fn find(&mut self) -> Result<(), AppError>
    {
        let query = self.query()?;
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let document = &open.file.document;
        // What is found in this file takes the place of what was found in many.
        self.many = SearchOfMany::default();
        self.found = find_all(document, 0..document.end(), &query, SearchOptions { limit: MOST_FOUND, ..SearchOptions::default() });
        self.side = BytesSide::Found;
        self.go_to_found(true);
        return Ok(());
    }

    /// Go to the next place that was found, or the one before, and round at the ends.
    pub(crate) fn go_to_found(&mut self, is_forward: bool)
    {
        let at = self.marked().start;
        let next = if is_forward
        {
            self.found.iter().find(|found| return found.at > at).or(self.found.first())
        }
        else
        {
            self.found.iter().rev().find(|found| return found.at < at).or(self.found.last())
        };
        if let Some(found) = next.copied()
        {
            self.go_to(found.at, u64::try_from(found.length).unwrap_or(1));
        }
    }

    /// Compute the checksums of what is marked, or of everything while only the cursor is.
    pub(crate) fn sum_up(&mut self) -> Result<(), AppError>
    {
        let marked = self.marked();
        if let Some(open) = &mut self.open
        {
            let document = &open.file.document;
            let range = if marked.end.saturating_sub(marked.start) > 1 { marked } else { 0..document.end() };
            open.checksums = digests(document, range, DigestKind::ALL.as_slice()).map_err(AppError::Usage)?;
        }
        return Ok(());
    }

    /// Write the changes, a save with the checksum it needs. Returns what was done, in words.
    pub(crate) fn write(&mut self) -> Result<Option<String>, AppError>
    {
        let Some(open) = &mut self.open else
        {
            return Ok(None);
        };
        let checksum = if open.file.mend_checksum()? { ", with the checksum that the save needs" } else { "" };
        let written = open.file.write("bytes edited by hand")?;
        (open.fields, open.lists) = places_and_lists(&open.file);
        self.own_write()?;
        let Some(open) = &self.open else
        {
            return Ok(None);
        };
        if let Some(from) = &open.from
        {
            use crate::byte_editing::source::ByteSource;
            let length = usize::try_from(open.file.document.end()).map_err(|why| return AppError::Usage(why.to_string()))?;
            return put_part_back(from, &open.file.document.bytes_up_to(0, length)).map(Some);
        }
        return Ok(Some(format!("written{checksum}; the file from before is {}", written.backup)));
    }

    /// Keep the changes in the active profile of the game. The file goes back to what is on the disk.
    pub(crate) fn keep_in_profile(&mut self, game_root: &Path) -> Result<Option<KeptEdits>, AppError>
    {
        let Some(open) = &mut self.open else
        {
            return Ok(None);
        };
        let kept = open.file.keep_in_profile(game_root, None)?;
        (open.fields, open.lists) = places_and_lists(&open.file);
        return Ok(Some(kept));
    }

    /// Put the file on the disk back to what it was before the last edit, and open it anew.
    pub(crate) fn take_back(&mut self) -> Result<String, AppError>
    {
        let path = self.open.as_ref().map(|open| return open.file.path().to_path_buf());
        let path = path.ok_or_else(|| return AppError::Usage("no file is open".to_string()))?;
        let what = take_back_edit(&path)?;
        let (cursor, first_row) = (self.cursor, self.first_row);
        self.open(&path)?;
        self.go_to(cursor, 1);
        self.first_row = first_row;
        return Ok(what);
    }

    /// Show the page in the state that a setting of a picture names.
    pub(crate) fn look(&mut self, key: &str, value: &str) -> Result<(), AppError>
    {
        match key
        {
            "bytes-at" =>
            {
                self.goto = value.to_string();
                self.go_where_asked()?;
            }
            "bytes-mark" =>
            {
                let place = |text: &str| return parse_place(text).map_err(AppError::Usage);
                let (at, length) = value.split_once(',').unwrap_or((value, "1"));
                self.go_to(place(at)?, place(length)?);
            }
            "bytes-follow" =>
            {
                let (here, others) = value.split_once(';').unwrap_or((value, ""));
                self.following.here = here.to_string();
                self.following.others = others.split(';').filter_map(|other| return other.split_once('=')).map(|(path, wish)| return (PathBuf::from(path), wish.to_string())).collect();
                self.side = BytesSide::Following;
                self.follow_value(&eframe::egui::Context::default())?;
            }
            "bytes-template" =>
            {
                let (template, field) = value.split_once(';').unwrap_or((value, ""));
                self.side = BytesSide::Template;
                self.show_template_with(Path::new(template), field)?;
            }
            "bytes-find" =>
            {
                let (kind, sought) = value.split_once(':').unwrap_or(("hex", value));
                (self.search_kind, self.search) = (kind.to_string(), sought.to_string());
                self.find()?;
            }
            "bytes-type" =>
            {
                let digits = value.chars().filter_map(|digit| return u8::try_from(digit.to_digit(16)?).ok());
                for digit in digits
                {
                    self.type_digit(digit)?;
                }
            }
            "bytes-against" => self.compare_with(Path::new(value))?,
            "bytes-names" => self.compare_by_names(Path::new(value)),
            _ =>
            {
                self.side = match value
                {
                    "fields" => BytesSide::Fields,
                    "found" => BytesSide::Found,
                    "code" => BytesSide::Code,
                    "compared" => BytesSide::Compared,
                    "checksums" => BytesSide::Checksums,
                    "template" => BytesSide::Template,
                    "script" => BytesSide::Script,
                    "change" => BytesSide::Change,
                    "notes" => BytesSide::Notes,
                    "texts" => BytesSide::Texts,
                    "inside" => BytesSide::Inside,
                    "follow" => BytesSide::Following,
                    "rows" =>
                    {
                        self.find_rows(&eframe::egui::Context::default(), self.cursor, None)?;
                        BytesSide::Rows
                    }
                    "saves" =>
                    {
                        self.follow_saves(true)?;
                        self.side
                    }
                    "overview" => BytesSide::Overview,
                    "picture" =>
                    {
                        self.find_picture_width();
                        BytesSide::Picture
                    }
                    _ => BytesSide::Values,
                };
            }
        }
        return Ok(());
    }

    /// The name a package has for the byte at `at`.
    pub(crate) fn field_at(&self, at: u64) -> Option<&AnnotatedField>
    {
        let fields = &self.open.as_ref()?.fields;
        return fields.iter().find(|field| return place_of(field).contains(&at));
    }
}

/// The bytes a field takes up.
pub(crate) fn place_of(field: &AnnotatedField) -> std::ops::Range<u64>
{
    let start = u64::try_from(field.offset).unwrap_or(u64::MAX);
    return start..start.saturating_add(u64::try_from(field.length).unwrap_or(0));
}

fn named_places(file: &ByteFile) -> Vec<AnnotatedField>
{
    return file.save_fields().map(|annotated| return in_order(annotated.fields)).unwrap_or_default();
}

fn places_and_lists(file: &ByteFile) -> (Vec<AnnotatedField>, Vec<KnownList>)
{
    // Without its notes a file can still be looked at.
    let noted = noted_lists(file.path()).unwrap_or_default();
    let mut lists: Vec<KnownList> = noted.iter().map(NotedList::known).collect();
    let Some(annotated) = file.save_fields() else
    {
        return (Vec::new(), lists);
    };
    lists.extend(named_lists(&annotated));
    return (in_order(annotated.fields), lists);
}

fn in_order(mut fields: Vec<AnnotatedField>) -> Vec<AnnotatedField>
{
    fields.retain(|field| return !field.in_file_name && field.length > 0);
    fields.sort_by_key(|field| return field.offset);
    return fields;
}

/// The page shows places in hex, so they are typed in hex too; `0n100` is a decimal one.
pub(crate) fn parse_hex_place(text: &str) -> Result<u64, String>
{
    let text = text.trim();
    if let Some(decimal) = text.strip_prefix("0n")
    {
        return parse_place(decimal);
    }
    let digits = text.strip_prefix("0x").or_else(|| return text.strip_prefix('$')).unwrap_or(text).trim_end_matches('h');
    return u64::from_str_radix(digits, 16).map_err(|_| return format!("`{text}` is no place in hex"));
}
