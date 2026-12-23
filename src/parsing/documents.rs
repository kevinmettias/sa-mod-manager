// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
/// An escape sequence is three bytes: the backslash, then two hex digits.
const ESCAPE_BYTES: usize = 3;
const HEX_DIGITS: usize = 2;
const HEX_RADIX: u32 = 16;
/// The prefixes checked before the hex pair are all the document escapers.
const ESCAPE_PREFIX_COUNT: usize = 6;
/// Convert a documentation file to plain text before readme analysis. Packages
/// ship install notes as `.txt`, but also as Word `.rtf` or `.html`; parsed as
/// raw markup those never yield a placement instruction. Unknown extensions are
/// passed through unchanged.
pub(crate) fn document_text(path: &str, text: &str) -> String
{
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".rtf")
    {
        return rich_text_to_text(text);
    }
    if lower.ends_with(".html") || lower.ends_with(".htm")
    {
        return html_to_text(text);
    }
    return text.to_string();
}

fn html_to_text(html: &str) -> String
{
    let chars: Vec<char> = html.chars().collect();
    let mut output = String::new();
    let mut index = 0usize;
    while let Some(&character) = chars.get(index)
    {
        if character != '<'
        {
            output.push(character);
            index = index.saturating_add(1);
            continue;
        }
        let tag_start = index.saturating_add(1);
        let after_open = chars.get(tag_start..).unwrap_or_default();
        let tag_length = after_open
            .iter()
            .position(|character| *character == '>')
            .unwrap_or(after_open.len());
        let end = tag_start.saturating_add(tag_length);
        let tag: String = after_open.iter().take(tag_length).collect();
        let trimmed = tag.trim().trim_start_matches('/').to_ascii_lowercase();
        let name = trimmed
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_end_matches('/')
            .to_string();
        if name == "script" || name == "style"
        {
            index = skip_element(&chars, end, &name);
            continue;
        }
        if is_block_tag(&name)
        {
            output.push('\n');
        }
        index = end.saturating_add(1);
    }
    return normalize_plain_text(&decode_entities(&output));
}

/// Move past a `<script>`/`<style>` element's content, returning the index of
/// its closing tag (which the main loop then consumes).
fn skip_element(chars: &[char], start: usize, name: &str) -> usize
{
    let rest: String = chars.get(start..).unwrap_or_default().iter().collect();
    let close = format!("</{name}");
    let Some(position) = rest.to_ascii_lowercase().find(&close) else {
        return start.min(chars.len());
    };
    let consumed = rest[..position].chars().count();
    return start.saturating_add(consumed).min(chars.len());
}

/// Whether escaped control sequences also emit their literal text.
#[derive(Clone, Copy)]
enum ControlText
{
    Keep,
    Drop,
}

impl ControlText
{
    fn is_keeping(self) -> bool
    {
        return matches!(self, ControlText::Keep);
    }
}

fn is_block_tag(name: &str) -> bool
{
    return matches!(
        name,
        "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
    );
}

fn decode_entities(value: &str) -> String
{
    return value
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
}

/// Strip RTF control words and groups, keeping paragraphs and text. Hex escapes
/// are read as Latin-1, which covers the accented text mod readmes use.
pub(crate) fn rich_text_to_text(rich_text: &str) -> String
{
    let bytes = rich_text.as_bytes();
    let mut output = String::new();
    let mut index = 0usize;
    let mut depth = 0usize;
    let mut skip_depth: Option<usize> = None;
    while let Some(&byte) = bytes.get(index)
    {
        match byte
        {
            b'{' =>
            {
                depth = depth.saturating_add(1);
                if skip_depth.is_none()
                    && is_skipped_group_start(bytes.get(index..).unwrap_or_default())
                {
                    skip_depth = Some(depth);
                }
                index = index.saturating_add(1);
            }
            b'}' =>
            {
                if skip_depth == Some(depth)
                {
                    skip_depth = None;
                }
                depth = depth.saturating_sub(1);
                index = index.saturating_add(1);
            }
            b'\\' =>
            {
                index = consume_control(
                    bytes,
                    index,
                    if skip_depth.is_none()
                    {
                        ControlText::Keep
                    }
                    else
                    {
                        ControlText::Drop
                    },
                    &mut output,
                );
            }
            b'\r' | b'\n' =>
            {
                index = index.saturating_add(1);
            }
            _ =>
            {
                if skip_depth.is_none()
                {
                    output.push(byte as char);
                }
                index = index.saturating_add(1);
            }
        }
    }
    return normalize_plain_text(&output);
}

/// Groups whose entire contents are markup metadata, not document text.
fn is_skipped_group_start(bytes: &[u8]) -> bool
{
    let rest = bytes.get(1..).unwrap_or_default();
    let prefixes: [&[u8]; ESCAPE_PREFIX_COUNT] = [
        b"\\fonttbl",
        b"\\colortbl",
        b"\\stylesheet",
        b"\\info",
        b"\\pict",
        b"\\*",
    ];
    return prefixes.iter().any(|prefix| {
        rest.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    });
}

/// Consume one backslash sequence, returning the index after it.
fn consume_control(
    bytes: &[u8],
    index: usize,
    keep_text: ControlText,
    output: &mut String,
) -> usize
{
    let mut index = index.saturating_add(1);
    let Some(&next) = bytes.get(index) else {
        return index;
    };
    if is_escaped_literal(next)
    {
        if keep_text.is_keeping()
        {
            output.push(next as char);
        }
        return index.saturating_add(1);
    }
    if next == b'\''
    {
        let hex_start = index.saturating_add(1);
        let hex = bytes.get(hex_start..hex_start.saturating_add(HEX_DIGITS));
        if let Some(hex) = hex.and_then(|hex| std::str::from_utf8(hex).ok())
            && let Ok(value) = u8::from_str_radix(hex, HEX_RADIX)
            && keep_text.is_keeping()
        {
            output.push(value as char);
        }
        return index.saturating_add(ESCAPE_BYTES);
    }
    let start = index;
    while bytes.get(index).is_some_and(u8::is_ascii_alphabetic)
    {
        index = index.saturating_add(1);
    }
    let word = keep_text.is_keeping().then(|| {
        return bytes
            .get(start..index)
            .and_then(|word| std::str::from_utf8(word).ok())
            .unwrap_or("");
    });
    while bytes.get(index).is_some_and(|byte| byte.is_ascii_digit() || *byte == b'-')
    {
        index = index.saturating_add(1);
    }
    if bytes.get(index) == Some(&b' ')
    {
        index = index.saturating_add(1);
    }
    if let Some(word) = word
    {
        push_control_text(word, output);
    }
    return index;
}

/// A backslash followed by one of these emits the character itself.
fn is_escaped_literal(byte: u8) -> bool
{
    return byte == b'\\' || byte == b'{' || byte == b'}';
}

fn push_control_text(word: &str, output: &mut String)
{
    // dispatch-table: allow: readme control markup vocabulary
    match word
    {
        "par" | "line" | "row" => output.push('\n'),
        "tab" | "cell" => output.push('\t'),
        "emdash" => output.push('\u{2014}'),
        "endash" => output.push('\u{2013}'),
        "lquote" => output.push('\u{2018}'),
        "rquote" => output.push('\u{2019}'),
        "ldblquote" => output.push('\u{201c}'),
        "rdblquote" => output.push('\u{201d}'),
        _ =>
        {}
    }
}

/// Collapse runs of blank lines and trailing spaces introduced by markup.
fn normalize_plain_text(value: &str) -> String
{
    let mut lines: Vec<&str> = Vec::new();
    let mut blank = true;
    for line in value.lines()
    {
        let line = line.trim_end();
        let is_blank = line.trim().is_empty();
        if is_blank && blank
        {
            continue;
        }
        blank = is_blank;
        lines.push(line);
    }
    return lines.join("\n").trim().to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn rich_text_readmes_lose_markup_but_keep_instructions()
    {
        let rtf = r#"
{\rtf1\ansi\ansicpg1252\deff0
{\fonttbl{\f0\fswiss Arial;}}
{\*\generator Riched20;}
\viewkind4\uc1
\pard Installation:\par
{\b Place} MoreGore.dll in the \b scripts\b0  folder.\par
Set BleedRate\'20to 50.
}"#;
        let text = document_text("Readme.rtf", rtf);
        assert!(!text.contains("\\pard"), "control words are gone: {text}");
        assert!(text.contains("Installation:"));
        assert!(text.contains("MoreGore.dll in the"));
        assert!(text.contains("BleedRate to 50"));
        assert!(!text.contains("Riched20"));
    }

    #[test]
    fn html_documents_lose_tags_scripts_and_entities()
    {
        let html = "<html><head><style>body{color:red}</style></head>\
                    <body><h1>Install</h1><p>Copy files to &quot;scripts&quot;.</p>\
                    <script>alert(1)</script>Done &amp; dusted<br>Next line</body></html>";
        let text = document_text("readme.html", html);
        assert!(text.contains("Install"));
        assert!(text.contains("Copy files to \"scripts\""));
        assert!(text.contains("Done & dusted"));
        assert!(text.contains("Next line"));
        assert!(!text.contains("alert"));
        assert!(!text.contains("color:red"));
    }

    #[test]
    fn plain_text_is_passed_through_unchanged()
    {
        let text = "Install notes\nline two\n";
        assert_eq!(document_text("readme.txt", text), text);
    }
}
