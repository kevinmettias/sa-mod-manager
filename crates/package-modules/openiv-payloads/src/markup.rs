//! A minimal reader for assembly.xml markup: text nodes, element tags and quoted attributes, skipping comments, CDATA, processing instructions and doctypes.

use crate::xml_entities::xml_unescape;

pub(crate) enum Node
{
    Tag(Tag),
    Text(String),
}

pub(crate) struct Tag
{
    pub(crate) name: String,
    pub(crate) attributes: String,
    pub(crate) closing: bool,
    pub(crate) self_closing: bool,
}

pub(crate) fn nodes(text: &str) -> Vec<Node>
{
    let mut found = Vec::new();
    let mut remaining = text;
    while !remaining.is_empty()
    {
        let Some(offset) = remaining.find('<') else
        {
            push_text(&mut found, remaining);
            break;
        };
        let Some((before, rest)) = remaining.split_at_checked(offset) else
        {
            break;
        };
        push_text(&mut found, before);
        if let Some(after) = skipped_rest(rest)
        {
            remaining = after;
            continue;
        }
        let Some((tag, after)) = rest.split_once('>') else
        {
            break;
        };
        found.push(Node::Tag(parse_tag(tag.strip_prefix('<').unwrap_or(tag))));
        remaining = after;
    }
    return found;
}

fn push_text(nodes: &mut Vec<Node>, text: &str)
{
    let trimmed = text.trim();
    if !trimmed.is_empty()
    {
        nodes.push(Node::Text(xml_unescape(trimmed)));
    }
}

/// The text after a construct that is not an element (comment, CDATA,
/// processing instruction or doctype), or `None` when the text starts with a
/// real tag or the construct is never closed.
fn skipped_rest(rest: &str) -> Option<&str>
{
    let terminator = if rest.starts_with("<!--")
    {
        "-->"
    }
    else if rest.starts_with("<![CDATA[")
    {
        "]]>"
    }
    else if rest.starts_with("<?")
    {
        "?>"
    }
    else if rest.starts_with("<!")
    {
        ">"
    }
    else
    {
        return None;
    };
    return rest.split_once(terminator).map(|(_, after)| after);
}

fn parse_tag(body: &str) -> Tag
{
    let trimmed = body.trim();
    if let Some(name) = trimmed.strip_prefix('/')
    {
        return Tag {
            name: name.trim().to_string(),
            attributes: String::new(),
            closing: true,
            self_closing: false,
        };
    }
    let (body, self_closing) = match trimmed.strip_suffix('/')
    {
        Some(stripped) => (stripped.trim_end(), true),
        None => (trimmed, false),
    };
    let name_end = body
        .find(|character: char| character.is_whitespace())
        .unwrap_or(body.len());
    return Tag {
        name: body.get(..name_end).unwrap_or(body).to_string(),
        attributes: body.get(name_end..).unwrap_or_default().to_string(),
        closing: false,
        self_closing,
    };
}

pub(crate) fn attribute(attributes: &str, wanted: &str) -> Option<String>
{
    let pattern = format!("{wanted}=");
    let mut rest = attributes;
    while let Some((before, after_pattern)) = rest.split_once(&pattern)
    {
        let boundary = before.chars().next_back().is_none_or(char::is_whitespace);
        if boundary
        {
            let after = after_pattern.trim_start();
            let quote = after.chars().next();
            let quoted = quote.filter(|quote| *quote == '"' || *quote == '\'');
            if let Some(quote) = quoted
            {
                let inner = after.strip_prefix(quote)?;
                return inner
                    .split_once(quote)
                    .map(|(value, _)| xml_unescape(value));
            }
        }
        rest = after_pattern;
    }
    return None;
}
