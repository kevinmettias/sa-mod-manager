/// A quoted LOOT value is wrapped in a matching pair of quotes.
const QUOTE_PAIR_BYTES: usize = 2;
use serde::Serialize;
use std::collections::BTreeMap;

/// One `plugins:` entry from a LOOT userlist or masterlist. Only the fields
/// the load-order solver can act on are kept; messages, tags, dirty edits and
/// other metadata are ignored.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct LootPluginRule
{
    pub(crate) name: String,
    pub(crate) after: Vec<String>,
    pub(crate) before: Vec<String>,
    /// LOOT's `req` list: each named plugin must load before this one.
    pub(crate) required: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct LootGroupRule
{
    pub(crate) name: String,
    pub(crate) after: Vec<String>,
}

/// The ordering-relevant part of a LOOT YAML document.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct LootRules
{
    pub(crate) plugins: Vec<LootPluginRule>,
    pub(crate) groups: Vec<LootGroupRule>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section
{
    Ignore,
    Plugins,
    Groups,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ListField
{
    Ignore,
    After,
    Before,
    Required,
}

/// The list a following block `- item` line belongs to. `scope` is the index
/// of the plugin or group entry being built. An `Ignore` field swallows nested
/// list items (`msg:`, `dirty:`) so they are not mistaken for new entries.
#[derive(Clone, Copy)]
struct PendingList
{
    field: ListField,
    scope: usize,
}

/// Parser position shared across the per-section line handlers.
struct ParseState
{
    section: Section,
    entry: Option<usize>,
    entry_indent: usize,
    pending: Option<PendingList>,
}

impl ParseState
{
    fn new() -> Self
    {
        return ParseState {
            section: Section::Ignore,
            entry: None,
            entry_indent: 0,
            pending: None,
        };
    }

    fn open_section(&mut self, content: &str)
    {
        self.section = section_for(content);
        self.entry = None;
        self.pending = None;
    }
}

/// One `key: value` line, already split.
struct KeyLine<'a>
{
    key: &'a str,
    value: Option<&'a str>,
}

/// Parse the small YAML subset LOOT uses for ordering rules: top-level
/// `plugins:` and `groups:` sequences, `name:`/`after:`/`before:`/`req:`/
/// `group:` keys, block lists and inline `[a, b]` lists, quoted scalars and
/// comments. Unknown keys are skipped with their nested lists.
/// Merge another LOOT document into `target` the way LOOT combines a
/// masterlist and a userlist: a plugin rule unions its ordering lists (a later
/// document adds to an earlier one) and a later group assignment wins; group
/// rules union their `after` lists. An unlisted plugin still falls to the
/// default group at translation time.
pub(crate) fn merge_loot_rules(target: &mut LootRules, addition: LootRules)
{
    for rule in addition.plugins
    {
        let existing = target
            .plugins
            .iter_mut()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&rule.name));
        if let Some(existing) = existing
        {
            extend_unique(&mut existing.after, rule.after);
            extend_unique(&mut existing.before, rule.before);
            extend_unique(&mut existing.required, rule.required);
            if rule.group.is_some()
            {
                existing.group = rule.group;
            }
            continue;
        }
        target.plugins.push(rule);
    }
    for group in addition.groups
    {
        let existing = target
            .groups
            .iter_mut()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(&group.name));
        if let Some(existing) = existing
        {
            extend_unique(&mut existing.after, group.after);
            continue;
        }
        target.groups.push(group);
    }
}

fn extend_unique(target: &mut Vec<String>, addition: Vec<String>)
{
    for item in addition
    {
        if !target.iter().any(|known| known.eq_ignore_ascii_case(&item))
        {
            target.push(item);
        }
    }
}

pub(crate) fn parse_loot_rules(text: &str) -> LootRules
{
    // A UTF-8 BOM on the first key would stop the top-level section from
    // opening, silently yielding an empty document.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = resolve_loot_anchors(text);
    let mut rules = LootRules::default();
    let mut state = ParseState::new();
    for raw in text.lines()
    {
        let line = strip_comment(raw);
        let content = line.trim();
        if content.is_empty()
        {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0
        {
            state.open_section(content);
            continue;
        }
        match state.section
        {
            Section::Ignore =>
            {}
            Section::Plugins => handle_plugin_line(&mut rules, &mut state, content, indent),
            Section::Groups => handle_group_line(&mut rules, &mut state, content, indent),
        }
    }
    return rules;
}

/// Replace the YAML anchors/aliases a LOOT masterlist uses for shared ordering
/// values. An anchor on a scalar (`group: &g UI`) or a flow list
/// (`after: &base [a, b]`) is recorded; a later `*name` is expanded, splicing a
/// flow list into another flow list. Mapping anchors (`- &message`) carry the
/// message objects this reader ignores and are left untouched.
fn resolve_loot_anchors(text: &str) -> String
{
    let mut anchors: BTreeMap<String, String> = BTreeMap::new();
    let mut resolved = String::with_capacity(text.len());
    for raw in text.lines()
    {
        let mut line = raw.to_string();
        if let Some((name, value, cleaned)) = take_anchor(&line)
        {
            line = cleaned;
            let value = value.trim();
            if !value.is_empty()
            {
                anchors.insert(name, value.to_string());
            }
        }
        let expand_aliases_value = expand_aliases(&line, &anchors);
        resolved.push_str(&expand_aliases_value);
        resolved.push('\n');
    }
    return resolved;
}

/// Find the first unquoted anchor on a line and return its name, its value text
/// (the remainder of the line after the anchor) and the line with the anchor
/// token removed.
fn take_anchor(line: &str) -> Option<(String, String, String)>
{
    let index = find_unquoted(line, '&')?;
    let rest = &line[index + 1..];
    let name_len = rest
        .chars()
        .take_while(|character| {
            character.is_ascii_alphanumeric() || *character == '_' || *character == '-'
        })
        .count();
    if name_len == 0
    {
        return None;
    }
    let name = rest[..name_len].to_string();
    let after_name = &rest[name_len..];
    let value = after_name.trim_start().to_string();
    let mut cleaned = String::with_capacity(line.len());
    cleaned.push_str(&line[..index]);
    cleaned.push_str(after_name.trim_start());
    return Some((name, value, cleaned));
}

fn find_unquoted(text: &str, target: char) -> Option<usize>
{
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices()
    {
        if let Some(active) = quote
        {
            if character == active
            {
                quote = None;
            }
            continue;
        }
        if character == '\'' || character == '"'
        {
            quote = Some(character);
            continue;
        }
        if character == target
        {
            return Some(index);
        }
    }
    return None;
}

/// Expand `*name` aliases outside quoted scalars. Inside a flow list, an alias
/// of a flow list contributes that list's items rather than a nested list.
fn expand_aliases(line: &str, anchors: &BTreeMap<String, String>) -> String
{
    if !line.contains('*') || anchors.is_empty()
    {
        return line.to_string();
    }
    let characters: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    let mut index = 0;
    while index < characters.len()
    {
        let character = characters[index];
        if let Some(active) = quote
        {
            result.push(character);
            if character == active
            {
                quote = None;
            }
            index += 1;
            continue;
        }
        if character == '\'' || character == '"'
        {
            quote = Some(character);
            result.push(character);
            index += 1;
            continue;
        }
        if character != '*'
        {
            result.push(character);
            index += 1;
            continue;
        }
        let name_len = characters[index + 1..]
            .iter()
            .take_while(|candidate| {
                candidate.is_ascii_alphanumeric() || **candidate == '_' || **candidate == '-'
            })
            .count();
        if name_len == 0
        {
            result.push(character);
            index += 1;
            continue;
        }
        let name: String = characters[index + 1..index + 1 + name_len].iter().collect();
        let Some(value) = anchors.get(&name) else {
            result.push(character);
            index += 1;
            continue;
        };
        let before: String = characters[..index].iter().collect();
        let inside_flow = before.rfind('[').is_some_and(|open| {
            before.rfind(']').is_none_or(|close| open > close)
        });
        let flow_value = value.starts_with('[') && value.ends_with(']');
        if inside_flow && flow_value
        {
            let inner = value.trim_start_matches('[').trim_end_matches(']').trim();
            result.push_str(inner);
        }
        else
        {
            result.push_str(value);
        }
        index += 1 + name_len;
    }
    return result;
}

fn handle_plugin_line(rules: &mut LootRules, state: &mut ParseState, content: &str, indent: usize)
{
    if let Some(item) = list_item(content)
    {
        let entry_indent = state.entry_indent;
        if let Some(open) = state.pending.filter(|_| indent > entry_indent)
        {
            // A scalar item belongs to the open list even when a hand-written
            // file indents it no deeper than its key: YAML allows an
            // indentationless block sequence. A mapping inside an ignored
            // key's block (`msg:`, `dirty:`) is that block's content, not a
            // new entry.
            if split_key(item).is_none()
            {
                append_plugin_item(&mut rules.plugins[open.scope], open.field, item);
                return;
            }
            if open.field == ListField::Ignore
            {
                return;
            }
        }
        let Some((key, value)) = split_key(item) else {
            return;
        };
        rules.plugins.push(LootPluginRule::default());
        let index = rules.plugins.len() - 1;
        state.entry = Some(index);
        state.entry_indent = indent;
        let line = KeyLine { key, value };
        state.pending = plugin_key(&mut rules.plugins[index], index, line);
        return;
    }
    let (Some(index), true) = (state.entry, indent > state.entry_indent) else {
        return;
    };
    let Some((key, value)) = split_key(content) else {
        return;
    };
    let line = KeyLine { key, value };
    state.pending = plugin_key(&mut rules.plugins[index], index, line);
}

fn handle_group_line(rules: &mut LootRules, state: &mut ParseState, content: &str, indent: usize)
{
    if let Some(item) = list_item(content)
    {
        let entry_indent = state.entry_indent;
        if let Some(open) = state.pending.filter(|_| indent > entry_indent)
        {
            if split_key(item).is_none()
            {
                append_group_item(&mut rules.groups[open.scope], open.field, item);
                return;
            }
            if open.field == ListField::Ignore
            {
                return;
            }
        }
        let Some((key, value)) = split_key(item) else {
            return;
        };
        rules.groups.push(LootGroupRule::default());
        let index = rules.groups.len() - 1;
        state.entry = Some(index);
        state.entry_indent = indent;
        let line = KeyLine { key, value };
        state.pending = group_key(&mut rules.groups[index], index, line);
        return;
    }
    let (Some(index), true) = (state.entry, indent > state.entry_indent) else {
        return;
    };
    let Some((key, value)) = split_key(content) else {
        return;
    };
    let line = KeyLine { key, value };
    state.pending = group_key(&mut rules.groups[index], index, line);
}
