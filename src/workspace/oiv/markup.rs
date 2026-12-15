//! A minimal reader for assembly.xml markup: text nodes, element tags and quoted attributes, skipping comments, CDATA, processing instructions and doctypes.

use super::xml_unescape;

#[derive(Clone)]
pub(super) enum OivNode
{
    Tag(OivTag),
    Text(String),
}

#[derive(Clone)]
pub(super) struct OivTag
{
    pub(super) name: String,
    pub(super) attributes: String,
    pub(super) closing: bool,
    pub(super) self_closing: bool,
}

pub(super) fn oiv_nodes(text: &str) -> Vec<OivNode>
{
    let mut nodes = Vec::new();
    let mut remaining = text;
    while !remaining.is_empty()
    {
        let Some(offset) = remaining.find('<') else
        {
            push_oiv_text(&mut nodes, remaining);
            break;
        };
        let Some((before, rest)) = remaining.split_at_checked(offset) else
        {
            break;
        };
        push_oiv_text(&mut nodes, before);
        if let Some(after) = oiv_skipped_rest(rest)
        {
            remaining = after;
            continue;
        }
        let Some((tag, after)) = rest.split_once('>') else
        {
            break;
        };
        nodes.push(OivNode::Tag(parse_oiv_tag(tag.strip_prefix('<').unwrap_or(tag))));
        remaining = after;
    }
    return nodes;
}

pub(super) fn push_oiv_text(nodes: &mut Vec<OivNode>, text: &str)
{
    let trimmed = text.trim();
    if !trimmed.is_empty()
    {
        nodes.push(OivNode::Text(xml_unescape(trimmed)));
    }
}

/// The text after a construct that is not an element (comment, CDATA,
/// processing instruction or doctype), or `None` when the text starts with a
/// real tag or the construct is never closed.
pub(super) fn oiv_skipped_rest(rest: &str) -> Option<&str>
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

pub(super) fn parse_oiv_tag(body: &str) -> OivTag
{
    let trimmed = body.trim();
    if let Some(name) = trimmed.strip_prefix('/')
    {
        return OivTag {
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
    return OivTag {
        name: body[..name_end].to_string(),
        attributes: body[name_end..].to_string(),
        closing: false,
        self_closing,
    };
}

pub(super) fn oiv_attribute(attributes: &str, wanted: &str) -> Option<String>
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
