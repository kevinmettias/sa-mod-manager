//! A minimal reader for assembly.xml markup: text nodes, element tags and quoted attributes, skipping comments, CDATA, processing instructions and doctypes.

use super::xml_unescape;

/// XML construct terminators: `-->`, `]]>` are three bytes, `?>` is two.
pub(super) const MARKUP_TERMINATOR_BYTES: usize = 3;

pub(super) const PI_TERMINATOR_BYTES: usize = 2;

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
    let mut position = 0;
    while position < text.len()
    {
        let Some(offset) = text[position..].find('<') else
        {
            push_oiv_text(&mut nodes, &text[position..]);
            break;
        };
        let tag_start = position + offset;
        push_oiv_text(&mut nodes, &text[position..tag_start]);
        let rest = &text[tag_start..];
        if let Some(skipped) = oiv_skipped_length(rest)
        {
            position = tag_start + skipped;
            continue;
        }
        let Some(end) = rest.find('>') else
        {
            break;
        };
        nodes.push(OivNode::Tag(parse_oiv_tag(&rest[1..end])));
        position = tag_start + end + 1;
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

/// Length of a construct that is not an element (comment, CDATA, processing
/// instruction or doctype), or `None` when the text starts with a real tag.
pub(super) fn oiv_skipped_length(rest: &str) -> Option<usize>
{
    if rest.starts_with("<!--")
    {
        return rest.find("-->").map(|end| end + MARKUP_TERMINATOR_BYTES);
    }
    if rest.starts_with("<![CDATA[")
    {
        return rest.find("]]>").map(|end| end + MARKUP_TERMINATOR_BYTES);
    }
    if rest.starts_with("<?")
    {
        return rest.find("?>").map(|end| end + PI_TERMINATOR_BYTES);
    }
    if rest.starts_with("<!")
    {
        return rest.find('>').map(|end| end + 1);
    }
    return None;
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
    while let Some(position) = rest.find(&pattern)
    {
        let boundary = position == 0
            || rest[..position]
                .chars()
                .next_back()
                .map(|character| character.is_whitespace())
                .unwrap_or(false);
        if boundary
        {
            let after = rest[position + pattern.len()..].trim_start();
            let quote = after.chars().next();
            let quoted = quote.filter(|quote| *quote == '"' || *quote == '\'');
            if let Some(quote) = quoted
            {
                let inner = &after[1..];
                return inner
                    .find(quote)
                    .map(|end| xml_unescape(&inner[..end]));
            }
        }
        rest = &rest[position + pattern.len()..];
    }
    return None;
}
