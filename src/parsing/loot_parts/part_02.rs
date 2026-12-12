
fn plugin_key(plugin: &mut LootPluginRule, scope: usize, line: KeyLine<'_>) -> Option<PendingList>
{
    return match line.key.trim()
    {
        "name" =>
        {
            if let Some(name) = line.value.and_then(unquote_value)
            {
                plugin.name = name;
            }
            None
        }
        "group" =>
        {
            if let Some(group) = line.value.and_then(unquote_value)
            {
                plugin.group = Some(group);
            }
            None
        }
        "after" | "before" | "req" =>
        {
            let field = match line.key.trim()
            {
                "after" => ListField::After,
                "before" => ListField::Before,
                _ => ListField::Required,
            };
            if let Some(value) = line.value
            {
                for item in flow_items(value)
                {
                    append_plugin_item(plugin, field, &item);
                }
            }
            Some(PendingList {
                field,
                scope,
            })
        }
        _ => Some(PendingList {
            field: ListField::Ignore,
            scope,
        }),
    };
}

fn append_plugin_item(plugin: &mut LootPluginRule, field: ListField, item: &str)
{
    let Some(value) = unquote_value(item) else {
        return;
    };
    match field
    {
        ListField::After => plugin.after.push(value),
        ListField::Before => plugin.before.push(value),
        ListField::Required => plugin.required.push(value),
        ListField::Ignore =>
        {}
    }
}

fn group_key(group: &mut LootGroupRule, scope: usize, line: KeyLine<'_>) -> Option<PendingList>
{
    return match line.key.trim()
    {
        "name" =>
        {
            if let Some(name) = line.value.and_then(unquote_value)
            {
                group.name = name;
            }
            None
        }
        "after" =>
        {
            if let Some(value) = line.value
            {
                for item in flow_items(value)
                {
                    append_group_item(group, ListField::After, &item);
                }
            }
            Some(PendingList {
                field: ListField::After,
                scope,
            })
        }
        _ => Some(PendingList {
            field: ListField::Ignore,
            scope,
        }),
    };
}

fn append_group_item(group: &mut LootGroupRule, field: ListField, item: &str)
{
    if field != ListField::After
    {
        return;
    }
    if let Some(value) = unquote_value(item)
    {
        group.after.push(value);
    }
}

fn section_for(content: &str) -> Section
{
    let Some((key, _)) = split_key(content) else {
        return Section::Ignore;
    };
    return match key.trim()
    {
        "plugins" => Section::Plugins,
        "groups" => Section::Groups,
        _ => Section::Ignore,
    };
}

/// Split `key: value` at the first colon outside quotes. The value is `None`
/// when nothing (or only whitespace) follows the colon.
fn split_key(content: &str) -> Option<(&str, Option<&str>)>
{
    let mut quote: Option<char> = None;
    for (index, character) in content.char_indices()
    {
        match quote
        {
            Some(active) =>
            {
                if character == active
                {
                    quote = None;
                }
            }
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == ':' => return split_at_key(content, index),
            None =>
            {}
        }
    }
    return None;
}

fn split_at_key(content: &str, colon: usize) -> Option<(&str, Option<&str>)>
{
    let key = content[..colon].trim();
    if key.is_empty()
    {
        return None;
    }
    let value = content[colon + 1..].trim();
    if value.is_empty()
    {
        return Some((key, None));
    }
    return Some((key, Some(value)));
}

/// A `- item` line, returning the text after the dash. Only a dash followed by
/// whitespace (or alone) is a list item.
fn list_item(content: &str) -> Option<&str>
{
    let rest = content.strip_prefix('-')?;
    if rest.is_empty()
    {
        return Some("");
    }
    let first = rest.as_bytes()[0];
    if first == b' ' || first == b'\t'
    {
        return Some(rest.trim_start());
    }
    return None;
}

/// Drop a YAML comment: `#` at the start of a value or after whitespace,
/// outside quotes. A `#` inside a quoted or unspaced name is kept.
fn strip_comment(raw: &str) -> &str
{
    let mut quote: Option<char> = None;
    let mut previous_whitespace = true;
    for (index, character) in raw.char_indices()
    {
        match quote
        {
            Some(active) =>
            {
                if character == active
                {
                    quote = None;
                }
            }
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == '#' && previous_whitespace =>
            {
                return raw[..index].trim_end();
            }
            None =>
            {}
        }
        previous_whitespace = character.is_whitespace();
    }
    return raw;
}

fn flow_items(value: &str) -> Vec<String>
{
    let value = value.trim();
    if value.starts_with('[')
    {
        let inner = value.trim_start_matches('[');
        let inner = inner.strip_suffix(']').unwrap_or(inner);
        return split_flow(inner)
            .into_iter()
            .filter_map(unquote_value)
            .collect();
    }
    return unquote_value(value).into_iter().collect();
}

fn split_flow(inner: &str) -> Vec<&str>
{
    let mut parts = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    for (index, character) in inner.char_indices()
    {
        match quote
        {
            Some(active) =>
            {
                if character == active
                {
                    quote = None;
                }
            }
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == ',' =>
            {
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            None =>
            {}
        }
    }
    parts.push(&inner[start..]);
    return parts;
}

/// Strip one layer of matching single or double quotes; single-quoted YAML
/// escapes an inner quote by doubling it.
fn unquote_value(value: &str) -> Option<String>
{
    let value = value.trim();
    if value.is_empty()
    {
        return None;
    }
    if is_quoted(value, b'\'')
    {
        return Some(value[1..value.len() - 1].replace("''", "'"));
    }
    if is_quoted(value, b'"')
    {
        return Some(
            value[1..value.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
        );
    }
    return Some(value.to_string());
}

/// Whether `value` starts and ends with the same quote byte.
fn is_quoted(value: &str, quote: u8) -> bool
{
    let bytes = value.as_bytes();
    return bytes.len() >= QUOTE_PAIR_BYTES && bytes[0] == quote && bytes[bytes.len() - 1] == quote;
}
