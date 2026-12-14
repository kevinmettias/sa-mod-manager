//! Finding a plausible version token, with an evidence snippet, in mod-page text.

pub(super) const API_KEY_MAX_BYTES: usize = 40;

pub(super) const SNIPPET_BEFORE_BYTES: usize = 60;

pub(super) const SNIPPET_AFTER_BYTES: usize = 20;

pub(super) const SNIPPET_MAX_CHARS: usize = 160;

/// Read the first plausible version after a label. With a pattern, the first
/// occurrence of the pattern wins; without one, the first occurrence of the
/// word "version" wins. Conservative by design: a page with no version token
/// reports none rather than guessing.
pub(crate) fn extract_page_version(
    text: &str,
    pattern: Option<&str>,
) -> Option<(String, String)>
{
    let lower = text.to_ascii_lowercase();
    if let Some(pattern) = pattern.map(str::trim).filter(|pattern| !pattern.is_empty())
    {
        let marker = pattern.to_ascii_lowercase();
        let mut search = 0;
        while let Some(found) = lower[search..].find(&marker)
        {
            let value_start = search + found + marker.len();
            if let Some((end, token)) = read_version_token(text, value_start)
            {
                return Some((token, page_evidence(text, value_start, end)));
            }
            search = value_start;
            if search >= lower.len()
            {
                break;
            }
        }
        return None;
    }
    let mut search = 0;
    while let Some(found) = lower[search..].find("version")
    {
        let label_start = search + found;
        let value_start = label_start + "version".len();
        if let Some((end, token)) = read_version_token(text, value_start)
        {
            if let Some(tag) = containing_tag_name(text, label_start)
                && is_markup_noise_tag(&tag)
            {
                search = value_start;
                continue;
            }
            return Some((token, page_evidence(text, value_start, end)));
        }
        search = value_start;
        if search >= lower.len()
        {
            break;
        }
    }
    return None;
}

pub(super) fn read_version_token(text: &str, start: usize) -> Option<(usize, String)>
{
    let mut index = start;
    while index < text.len()
    {
        let ch = text[index..].chars().next()?;
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if ch.is_ascii_digit() || ch == 'v' || ch == 'V'
        {
            break;
        }
        if !(ch.is_whitespace()
            || matches!(ch, '"' | '\'' | ':' | '=' | '>' | '(' | '[' | '|' | '-' | '_'))
        {
            return None;
        }
        index += ch.len_utf8();
    }
    let mut end = index;
    while end < text.len()
    {
        let ch = text[end..].chars().next()?;
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '+')
        {
            end += ch.len_utf8();
        }
        else
        {
            break;
        }
    }
    if end <= index
    {
        return None;
    }
    let token = text[index..end]
        .trim_end_matches(['.', '-', '_', '+'])
        .to_string();
    if token.is_empty() || token.len() > API_KEY_MAX_BYTES
    {
        return None;
    }
    if !token.chars().any(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let first = token.as_bytes().first().copied()?;
    let starts_like_a_version = first.is_ascii_digit()
        || ((first == b'v' || first == b'V')
            && token
                .as_bytes()
                .get(1)
                .map(|next| next.is_ascii_digit())
                .unwrap_or(false));
    if !starts_like_a_version
    {
        return None;
    }
    return Some((end, token));
}

pub(super) fn page_evidence(text: &str, start: usize, end: usize) -> String
{
    let mut from = start.saturating_sub(SNIPPET_BEFORE_BYTES);
    while from > 0 && !text.is_char_boundary(from)
    {
        from -= 1;
    }
    let mut to = (end + SNIPPET_AFTER_BYTES).min(text.len());
    while to < text.len() && !text.is_char_boundary(to)
    {
        to += 1;
    }
    let snippet = text[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
    let mut snippet = snippet.chars().take(SNIPPET_MAX_CHARS).collect::<String>();
    if to < text.len()
    {
        snippet.push_str(" ...");
    }
    return snippet;
}

/// The name of the markup tag a position sits inside, when it is inside an
/// unterminated tag. Used to ignore SVG `version="1.1"` attributes, which are
/// the drawing format rather than the mod's release.
pub(super) fn containing_tag_name(text: &str, position: usize) -> Option<String>
{
    let prefix = text.get(..position)?;
    let open = prefix.rfind('<')?;
    if prefix.get(open..)?.contains('>')
    {
        return None;
    }
    let name = prefix
        .get(open + 1..)?
        .trim_start_matches('/')
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '-'))
        .collect::<String>()
        .to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    return Some(name);
}

pub(super) fn is_markup_noise_tag(name: &str) -> bool
{
    return matches!(
        name,
        "svg" | "path" | "use" | "symbol" | "defs" | "g" | "mask" | "clippath"
            | "lineargradient" | "radialgradient"
    );
}
