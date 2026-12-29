//! The lines of a script, and what each of them asks for.

use super::Searched;
use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::values::parse_whole;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line
{
    pub(super) number: usize,
    pub(super) command: Command,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command
{
    /// `[ENABLE]` and `[DISABLE]`
    Half { is_on: bool },
    /// `alloc(name,size,near)`
    Reserve { name: String, size: usize, near: Option<String> },
    /// `dealloc(name)`
    Release { name: String },
    /// `aobscanmodule(name,module,bytes)` and its kin
    Search { name: String, area: Searched, pattern: BytePattern },
    /// `assert(place,bytes)`
    Expect { place: String, bytes: BytePattern },
    /// `registersymbol(name)`
    Share { name: String },
    Unshare { name: String },
    /// `label(name)`: a name that gets its place further down.
    Announce { name: String },
    /// `name:` where the name is one of the script's own.
    Label(String),
    /// `game.exe+1234:`
    Place(String),
    /// `db`, `dw`, `dd`, `dq`: how wide each is, and what they are.
    Data(Vec<Datum>),
    /// `readmem(place,size)`
    Copy { place: String, size: usize },
    /// `nop 5`
    Skip { count: usize },
    Instruction(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Datum
{
    Bytes(Vec<u8>),
    /// A number or a name, and in how many bytes.
    Word(String, usize),
}

/// The text without what is said in it for people.
fn without_comments(script: &str) -> Result<String, String>
{
    let mut plain = String::with_capacity(script.len());
    let mut rest = script;
    while let Some(character) = rest.chars().next()
    {
        if rest.starts_with("//")
        {
            rest = rest.find('\n').and_then(|end| return rest.get(end..)).unwrap_or_default();
        }
        else if character == '{' || rest.starts_with("/*")
        {
            let line = plain.matches('\n').count().saturating_add(1);
            let end = if character == '{' { "}" } else { "*/" };
            let (inside, behind) = rest.split_once(end).ok_or_else(|| return format!("line {line}: a comment has no end"))?;
            if inside.to_ascii_lowercase().starts_with("{$lua")
            {
                return Err(format!("line {line}: the script goes on in Lua, which is not run here"));
            }
            // The numbers of the lines stay what they are.
            plain.extend(inside.chars().filter(|character| return *character == '\n'));
            rest = behind;
        }
        else
        {
            plain.push(character);
            rest = rest.get(character.len_utf8()..).unwrap_or_default();
        }
    }
    return Ok(plain);
}

pub(super) fn lines_of(script: &str) -> Result<Vec<Line>, String>
{
    let plain = without_comments(script)?;
    let mut defined: Vec<(String, String)> = Vec::new();
    let mut announced: Vec<String> = Vec::new();
    let mut lines = Vec::new();
    for (index, text) in plain.lines().enumerate()
    {
        let number = index.saturating_add(1);
        let refused = |why: String| return format!("line {number}: {why}");
        let text = replaced(text.trim(), &defined);
        if text.is_empty()
        {
            continue;
        }
        if let Some((name, value)) = defines(&text)
        {
            defined.push((name, value));
            continue;
        }
        // `label: instruction` on one line is two.
        for text in cut_at_label(&text)
        {
            let Some(command) = command(text, &announced).map_err(refused)? else
            {
                continue;
            };
            if let Command::Announce { name } | Command::Reserve { name, .. } | Command::Search { name, .. } = &command
            {
                announced.push(name.clone());
            }
            lines.push(Line { number, command });
        }
    }
    return Ok(lines);
}

fn defines(text: &str) -> Option<(String, String)>
{
    let (name, arguments) = call(text)?;
    let (first, second) = arguments.split_once(',').filter(|_| return name == "define")?;
    return Some((first.trim().to_string(), second.trim().to_string()));
}

/// Put what was defined where its name stands as a word of its own.
fn replaced(text: &str, defined: &[(String, String)]) -> String
{
    let is_part = |character: Option<char>| return character.is_some_and(|character| return character.is_alphanumeric() || matches!(character, '_' | '.'));
    let mut text = text.to_string();
    for (name, value) in defined.iter().filter(|(name, _)| return !name.is_empty())
    {
        let mut done = String::new();
        let mut rest = text.as_str();
        while let Some((before, behind)) = rest.split_once(name.as_str())
        {
            let is_word = !is_part(before.chars().last().or_else(|| return done.chars().last())) && !is_part(behind.chars().next());
            done.push_str(before);
            done.push_str(if is_word { value } else { name });
            rest = behind;
        }
        done.push_str(rest);
        text = done;
    }
    return text;
}

/// `name(arguments)`, the name in small letters.
fn call(text: &str) -> Option<(String, &str)>
{
    let (name, rest) = text.split_once('(')?;
    let is_name = !name.trim().is_empty() && name.trim().chars().all(|character| return character.is_ascii_alphanumeric() || character == '_');
    return rest.trim_end().strip_suffix(')').filter(|_| return is_name).map(|arguments| return (name.trim().to_ascii_lowercase(), arguments));
}

fn cut_at_label(text: &str) -> Vec<&str>
{
    // `fs:[0]` and the text in `db 'a:b'` have a colon too.
    let at = text.find(':').filter(|at| {
        let before = text.get(..*at).unwrap_or_default();
        let is_data = data_width(before).is_some();
        let is_segment = ["cs", "ds", "es", "fs", "gs", "ss"].iter().any(|segment| return before.trim_end().to_ascii_lowercase().ends_with(segment) && before.contains([' ', '[', ',']));
        return !is_data && !is_segment;
    });
    let Some(at) = at else
    {
        return vec![text];
    };
    let (label, behind) = text.split_at(at.saturating_add(1));
    return [label.trim(), behind.trim()].into_iter().filter(|part| return !part.is_empty()).collect();
}

fn data_width(text: &str) -> Option<usize>
{
    // dispatch-table: allow: the words of the language
    return match text.split_whitespace().next()?.to_ascii_lowercase().as_str()
    {
        "db" => Some(1),
        "dw" => Some(2),
        "dd" => Some(4),
        "dq" => Some(8),
        _ => None,
    };
}

fn command(text: &str, announced: &[String]) -> Result<Option<Command>, String>
{
    let lower = text.to_ascii_lowercase();
    if lower == "[enable]" || lower == "[disable]"
    {
        return Ok(Some(Command::Half { is_on: lower == "[enable]" }));
    }
    if let Some(name) = text.strip_suffix(':')
    {
        let name = name.trim();
        let is_own = name.starts_with("@@") || announced.iter().any(|own| return own == name);
        return Ok(Some(if is_own { Command::Label(name.to_string()) } else { Command::Place(name.to_string()) }));
    }
    if let Some(width) = data_width(text)
    {
        return data(text.get(2..).unwrap_or_default().trim(), width).map(|data| return Some(Command::Data(data)));
    }
    if let Some((name, arguments)) = call(text)
        && let Some(known) = directive(&name, arguments)
    {
        return known;
    }
    let mut words = text.split_whitespace();
    if let (Some("nop"), Some(count), None) = (words.next().map(str::to_ascii_lowercase).as_deref(), words.next(), words.next())
        && let Ok(count) = usize::from_str_radix(count, 16)
    {
        return Ok(Some(Command::Skip { count }));
    }
    return Ok(Some(Command::Instruction(text.to_string())));
}

/// What a word with brackets asks for. `None` when it is no word of the language.
fn directive(name: &str, arguments: &str) -> Option<Result<Option<Command>, String>>
{
    let parts: Vec<String> = arguments.split(',').map(|part| return part.trim().to_string()).collect();
    let part = |index: usize| return parts.get(index).filter(|part| return !part.is_empty()).cloned().ok_or_else(|| return format!("`{name}` is missing something between its brackets"));
    let size = |index: usize| {
        let text = part(index)?;
        // Sizes are hex when they say so, and else what people mean by them.
        let number = parse_whole(text.trim_start_matches('#')).map_err(|_| return format!("`{text}` is no size"))?;
        return usize::try_from(number).map_err(|_| return format!("`{text}` is no size"));
    };
    let pattern = |index: usize| return BytePattern::parse(&part(index)?.replace(['x', 'X'], "?"));
    // dispatch-table: allow: the words of the language
    let command = match name
    {
        "alloc" | "globalalloc" => part(0).and_then(|name| return Ok(Command::Reserve { name, size: size(1)?, near: parts.get(2).cloned() })),
        "dealloc" => part(0).map(|name| return Command::Release { name }),
        "label" => return Some(announce_all(&parts)),
        "registersymbol" => part(0).map(|name| return Command::Share { name }),
        "unregistersymbol" => part(0).map(|name| return Command::Unshare { name }),
        "aobscan" => part(0).and_then(|name| return Ok(Command::Search { name, area: Searched::Everywhere, pattern: pattern(1)? })),
        "aobscanmodule" => part(0).and_then(|name| return Ok(Command::Search { name, area: Searched::Module(part(1)?), pattern: pattern(2)? })),
        "aobscanregion" => part(0).and_then(|name| return Ok(Command::Search { name, area: Searched::Between(part(1)?, part(2)?), pattern: pattern(3)? })),
        "assert" => part(0).and_then(|place| return Ok(Command::Expect { place, bytes: pattern(1)? })),
        "readmem" => part(0).and_then(|place| return Ok(Command::Copy { place, size: size(1)? })),
        "fullaccess" => return Some(Ok(None)),
        "createthread" | "loadlibrary" | "loadbinary" | "include" | "luacall" | "reassemble" => Err(format!("`{name}` is not done here")),
        _ => return None,
    };
    return Some(command.map(Some));
}

/// `label(one)`. Several at once are not part of the language.
fn announce_all(parts: &[String]) -> Result<Option<Command>, String>
{
    return match parts
    {
        [name] if !name.is_empty() => Ok(Some(Command::Announce { name: name.clone() })),
        _ => Err("`label` takes one name".to_string()),
    };
}

/// `90 90`, `'text',0`, `(float)1.5`, `name`
fn data(text: &str, width: usize) -> Result<Vec<Datum>, String>
{
    let mut data = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next()
    {
        if first == ',' || first.is_whitespace()
        {
            rest = rest.get(1..).unwrap_or_default();
            continue;
        }
        if matches!(first, '\'' | '"')
        {
            let inside = rest.get(1..).unwrap_or_default();
            let (text, behind) = inside.split_once(first).ok_or("a text has no end")?;
            data.push(Datum::Bytes(text.as_bytes().to_vec()));
            rest = behind;
            continue;
        }
        let end = rest.find([',', ' ', '\t']).unwrap_or(rest.len());
        let (word, behind) = rest.split_at(end);
        // A name begins with a letter, so this can be told before there is a program to look for names in.
        let is_number = first.is_ascii_digit() && !word.contains(['+', '-']);
        if is_number && u64::from_str_radix(word.trim_start_matches("0x"), 16).is_err()
        {
            return Err(format!("`{word}` is no number"));
        }
        data.push(Datum::Word(word.to_string(), width));
        rest = behind;
    }
    return if data.is_empty() { Err("there is nothing to write".to_string()) } else { Ok(data) };
}
