//! A list of records as a file that a spreadsheet program opens, and what was changed in it there.
//!
//! Each line says where its record is, and the first line which values its columns hold. So the file is enough to know
//! where every value goes, and lines and columns can be sorted, taken out and put in.

use super::{Change, Column, Records};
use crate::source::ByteSource;
use crate::values::{ValueKind, parse_place};

const PLACE: &str = "at";
/// It tells a spreadsheet program that the letters are Unicode.
const MARK: char = '\u{FEFF}';

/// The list with these columns, one line for each record.
#[must_use]
pub fn spreadsheet(list: &Records, source: &dyn ByteSource, columns: &[Column]) -> String
{
    let mut text = String::from("record,at");
    for column in columns
    {
        text.push(',');
        text.push_str(&quoted(&title(list, column)));
    }
    text.push('\n');
    for row in 0..list.count
    {
        let start = list.from.saturating_add(row.saturating_mul(u64::try_from(list.length).unwrap_or(0)));
        // With `0x` it is a text to a spreadsheet, which would read 0012 as 12 and 1E5 as 100000.
        text.push_str(&format!("{},0x{start:X}", row.saturating_add(1)));
        for column in columns
        {
            text.push(',');
            text.push_str(&quoted(&list.cell(source, row, column)));
        }
        text.push('\n');
    }
    if !text.is_ascii()
    {
        text.insert(0, MARK);
    }
    return text;
}

/// `i32 +8`, and for what can be of any length `text:24 +10`. A name stands behind it.
fn title(list: &Records, column: &Column) -> String
{
    let length = if column.kind.length().is_none() { format!(":{}", column.length) } else { String::new() };
    let name = list.name(column).map(|name| return format!(" {name}")).unwrap_or_default();
    return format!("{}{length} +{:X}{name}", column.kind.id(), column.offset);
}

/// The column that a title names. Others are the ones that somebody added for themselves.
fn column_of(title: &str) -> Option<Column>
{
    let (kind, offset) = title.trim().split_once(" +")?;
    let offset = usize::from_str_radix(offset.split(' ').next()?, 16).ok()?;
    let (kind, length) = kind.split_once(':').map_or((kind, None), |(kind, length)| return (kind, length.parse::<usize>().ok()));
    let kind = ValueKind::parse(kind).ok()?;
    return Some(Column { offset, length: kind.length().or(length)?, kind, is_same: false });
}

fn quoted(cell: &str) -> String
{
    let needs_it = cell.contains([',', ';', '\t', '"', '\n', '\r']) || cell.trim() != cell;
    return if needs_it { format!("\"{}\"", cell.replace('"', "\"\"")) } else { cell.to_string() };
}

/// What is different in the file from the bytes there are, to be written in one go.
///
/// # Errors
/// When the file does not say where its records are, or has a value that does not fit its place.
pub fn changes_of_spreadsheet(file: &[u8], source: &dyn ByteSource) -> Result<Vec<Change>, String>
{
    // A spreadsheet program saves in the letters of Windows unless it is told otherwise.
    let text = String::from_utf8(file.to_vec()).unwrap_or_else(|_| return file.iter().copied().map(char::from).collect());
    let text = text.trim_start_matches(MARK);
    let divider = divider(text);
    let mut lines = lines(text, divider).into_iter();
    let titles = lines.next().map(|(_, titles)| return titles).unwrap_or_default();
    let place = titles.iter().position(|title| return title.trim() == PLACE).ok_or_else(|| return format!("the first line has no `{PLACE}`, which says where each record is"))?;
    let columns: Vec<(usize, &String, Column)> = titles.iter().enumerate().filter_map(|(index, title)| return column_of(title).map(|column| return (index, title, column))).collect();
    if columns.is_empty()
    {
        return Err("the first line names no values, such as `i32 +8`".to_string());
    }
    let mut changes = Vec::new();
    for (number, cells) in lines.filter(|(_, cells)| return cells.iter().any(|cell| return !cell.trim().is_empty()))
    {
        let start = cells.get(place).map(|cell| return cell.trim()).unwrap_or_default();
        let start = parse_place(start).map_err(|_| return format!("line {number}: `{start}` is no place"))?;
        for (index, title, column) in &columns
        {
            let Some(cell) = cells.get(*index) else
            {
                continue;
            };
            let at = start.saturating_add(u64::try_from(column.offset).unwrap_or(u64::MAX));
            let before = source.bytes(at, column.length).ok_or_else(|| return format!("line {number}: the record at {start:#x} is not in this file"))?;
            if column.kind.show(&before).is_some_and(|shown| return shown == *cell)
            {
                continue;
            }
            // Where a comma stands in numbers, a semicolon stands between the cells.
            let is_real = matches!(column.kind, ValueKind::Number(number, _) if number.is_real());
            let value = if divider == ';' && is_real { cell.replace(',', ".") } else { cell.clone() };
            let bytes = column.kind.encode_for(&value, column.length).map_err(|why| return format!("line {number}, `{title}`: {why}"))?;
            if bytes != before
            {
                changes.push((at..at.saturating_add(u64::try_from(column.length).unwrap_or(0)), bytes));
            }
        }
    }
    changes.sort_by_key(|(range, _)| return range.start);
    return Ok(changes);
}

/// What stands between the cells: the one of the usual three that the first line has most of.
fn divider(text: &str) -> char
{
    let first = text.lines().next().unwrap_or_default();
    return [',', ';', '\t'].into_iter().rev().max_by_key(|divider| return first.matches(*divider).count()).unwrap_or(',');
}

/// The cells of each line, with the number of the line. What is in quotes can have dividers and new lines in it.
fn lines(text: &str, divider: char) -> Vec<(usize, Vec<String>)>
{
    let mut lines = Vec::new();
    let mut cells = Vec::new();
    let mut cell = String::new();
    let (mut number, mut began, mut is_quoted) = (1_usize, 1, false);
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next()
    {
        match letter
        {
            '"' if is_quoted && letters.peek() == Some(&'"') =>
            {
                letters.next();
                cell.push('"');
            }
            '"' if is_quoted || cell.is_empty() => is_quoted = !is_quoted,
            _ if letter == divider && !is_quoted => cells.push(std::mem::take(&mut cell)),
            '\n' if !is_quoted =>
            {
                cells.push(std::mem::take(&mut cell));
                lines.push((began, std::mem::take(&mut cells)));
                number = number.saturating_add(1);
                began = number;
            }
            '\r' if !is_quoted => (),
            _ =>
            {
                number = number.saturating_add(usize::from(letter == '\n'));
                cell.push(letter);
            }
        }
    }
    if !cell.is_empty() || !cells.is_empty()
    {
        cells.push(cell);
        lines.push((began, cells));
    }
    return lines;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    /// Three records of 16 bytes behind a head of 8: a number, a real one, and a name of eight letters.
    fn save() -> Vec<u8>
    {
        let mut bytes = vec![9; 8];
        for (number, real, name) in [(1_i32, 0.5_f32, "Infernus"), (-20, 1.5, "a, \"b\""), (300, -2.25, "")]
        {
            bytes.extend(number.to_le_bytes());
            bytes.extend(real.to_le_bytes());
            let mut letters = name.as_bytes().to_vec();
            letters.resize(8, 0);
            bytes.extend(letters);
        }
        return bytes;
    }

    fn list() -> Records
    {
        let column = |offset, kind: &str, length| return Column { offset, length, kind: ValueKind::parse(kind).expect("known"), is_same: false };
        return Records { from: 8, length: 16, count: 3, has_count: false, columns: vec![column(0, "i32", 4), column(4, "f32", 4), column(8, "text", 8)], names: vec![(0, "count".to_string())] };
    }

    #[test]
    fn a_list_goes_to_a_spreadsheet_and_only_what_was_changed_comes_back()
    {
        let (bytes, list) = (save(), list());
        let text = spreadsheet(&list, &bytes, &list.columns);
        assert_eq!(text, "record,at,i32 +0 count,f32 +4,text:8 +8\n1,0x8,1,0.5,Infernus\n2,0x18,-20,1.5,\"a, \"\"b\"\"\"\n3,0x28,300,-2.25,\n");
        assert_eq!(changes_of_spreadsheet(text.as_bytes(), &bytes), Ok(Vec::new()));
        let changed = text.replace("-20,1.5", "-20,1.75").replace("Infernus", "Bus");
        assert_eq!(changes_of_spreadsheet(changed.as_bytes(), &bytes), Ok(vec![(16..24, b"Bus\0\0\0\0\0".to_vec()), (28..32, 1.75_f32.to_le_bytes().to_vec())]));
    }

    #[test]
    fn it_may_be_sorted_shortened_and_written_down()
    {
        let bytes = save();
        // As a spreadsheet of a country saves it where 1,5 is a number, with a column of one's own.
        let text = "\u{FEFF}note;f32 +4;at\r\nthe last;-2,25;0x28\r\n;;\r\n\"first;\r\none\";7,5;0x8\r\n";
        assert_eq!(changes_of_spreadsheet(text.as_bytes(), &bytes), Ok(vec![(12..16, 7.5_f32.to_le_bytes().to_vec())]));
    }

    #[test]
    fn what_does_not_fit_is_said_with_its_line()
    {
        let bytes = save();
        let refused = |text: &str| return changes_of_spreadsheet(text.as_bytes(), &bytes).expect_err("refused");
        assert!(refused("i32 +0\n1").contains("no `at`"));
        assert!(refused("at,mine\n0x8,1").contains("names no values"));
        assert_eq!(refused("at,i32 +0\n0x8,1\n0x18,many").split(':').next(), Some("line 3, `i32 +0`"));
        assert!(refused("at,text:8 +8\n0x8,far too long").contains("the place has 8"));
        assert!(refused("at,i32 +0\n0x800,1").contains("is not in this file"));
        assert!(refused("at,i32 +0\nhere,1").contains("no place"));
    }
}
