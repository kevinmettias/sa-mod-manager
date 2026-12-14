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

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the LOOT rules under judgment are what these name.
    const SAMPLE_PLUGIN_COUNT: usize = 3;
    const SAMPLE_TWO: usize = 2;
    const THIRD_INDEX: usize = 2;

    #[test]
    fn merging_documents_unions_rules_and_lets_the_userlist_group_win()
    {
        let mut rules = parse_loot_rules(concat!(
            "plugins:\n",
            "  - name: a.esp\n",
            "    after: [b.esp]\n",
            "    group: base\n",
            "groups:\n",
            "  - name: ui\n",
            "    after: [base]\n",
        ));
        merge_loot_rules(
            &mut rules,
            parse_loot_rules(concat!(
                "plugins:\n",
                "  - name: a.esp\n",
                "    before: [c.esp]\n",
                "    group: ui\n",
            )),
        );
        let plugin = &rules.plugins[0];
        assert_eq!(plugin.after, vec!["b.esp".to_string()]);
        assert_eq!(plugin.before, vec!["c.esp".to_string()]);
        assert_eq!(plugin.group.as_deref(), Some("ui"));
        assert_eq!(rules.groups.len(), 1);
    }

    #[test]
    fn anchors_and_aliases_resolve_shared_ordering_values()
    {
        let text = concat!(
            "plugins:\n",
            "  - name: 'a.esp'\n",
            "    after: &base [b.esp, c.esp]\n",
            "    group: &shared UI\n",
            "  - name: 'd.esp'\n",
            "    after: *base\n",
            "    group: *shared\n",
            "  - name: 'e.esp'\n",
            "    after: [x.esp, *base]\n",
        );
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_PLUGIN_COUNT);
        assert_eq!(rules.plugins[0].after, vec!["b.esp", "c.esp"]);
        assert_eq!(
            rules.plugins[0].group.as_deref(),
            Some("UI"),
            "a scalar anchor is recorded without its token"
        );
        assert_eq!(
            rules.plugins[1].after,
            vec!["b.esp", "c.esp"],
            "a whole-value alias expands to the anchored flow list"
        );
        assert_eq!(rules.plugins[1].group.as_deref(), Some("UI"));
        assert_eq!(
            rules.plugins[THIRD_INDEX].after,
            vec!["x.esp", "b.esp", "c.esp"],
            "an alias inside a flow list splices the anchored items"
        );
    }

    #[test]
    fn a_utf8_bom_does_not_hide_the_first_section()
    {
        let rules = parse_loot_rules("\u{feff}plugins:\n  - name: a.esp\n    after: [b.esp]\n");
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].name, "a.esp");
        assert_eq!(rules.plugins[0].after, vec!["b.esp".to_string()]);
    }

    #[test]
    fn plugin_rules_support_block_flow_and_ignored_keys()
    {
        let text = "
# LOOT userlist
plugins:
  - name: 'SkyUI.esp'
    after:
      - 'Skyrim.esm'
    before: [\"HUD.esp\", 'MCM.esp']
    req:
      - 'Dawnguard.esm'
    group: 'UI'
    msg:
      - type: warn
        content: 'needs a patch'
        condition: 'file(\"x.esp\")'
    dirty:
      - crc: 0x1234
        util: 'TES5Edit'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        let plugin = &rules.plugins[0];
        assert_eq!(plugin.name, "SkyUI.esp");
        assert_eq!(plugin.after, vec!["Skyrim.esm".to_string()]);
        assert_eq!(plugin.before, vec!["HUD.esp".to_string(), "MCM.esp".to_string()]);
        assert_eq!(plugin.required, vec!["Dawnguard.esm".to_string()]);
        assert_eq!(plugin.group.as_deref(), Some("UI"));
    }

    #[test]
    fn group_rules_and_unquoted_scalars_parse()
    {
        let text = "
groups:
  - name: default
    description: 'base'
  - name: Patches
    after:
      - default
    after: [Overhauls]
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.groups.len(), SAMPLE_TWO);
        assert_eq!(rules.groups[0].name, "default");
        assert!(rules.groups[0].after.is_empty());
        assert_eq!(rules.groups[1].name, "Patches");
        assert_eq!(
            rules.groups[1].after,
            vec!["default".to_string(), "Overhauls".to_string()]
        );
    }

    /// Plugin sections in the text forms LOOT users write: a hash that is not
    /// a comment marker, and Windows line endings.
    const SAMPLE_PLUGIN_TEXTS: [(&str, &str, &[&str]); 2] = [
        (
            "plugins:\n  - name: Plugin#1.esp  # not a comment marker\n    after: ['A # B.esp'] # trailing\n",
            "Plugin#1.esp",
            &["A # B.esp"],
        ),
        (
            "plugins:\r\n  - name: 'A.esp'\r\n    after: ['B.esp']\r\n",
            "A.esp",
            &["B.esp"],
        ),
    ];

    #[test]
    fn plugin_text_forms_parse_to_the_same_rule()
    {
        for (text, name, after) in SAMPLE_PLUGIN_TEXTS
        {
            let rules = parse_loot_rules(text);
            assert_eq!(rules.plugins.len(), 1);
            assert_eq!(rules.plugins[0].name, name);
            let expected: Vec<String> = after.iter().map(|entry| entry.to_string()).collect();
            assert_eq!(rules.plugins[0].after, expected);
        }
    }

    #[test]
    fn other_sections_are_ignored()
    {
        let text = "
globals:
  - name: 'Global.esp'
    after: ['Other.esp']
bash_tags:
  - 'C.Climate'
plugins:
  - name: 'Real.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].name, "Real.esp");
    }

    #[test]
    fn nested_ignored_lists_do_not_become_plugins()
    {
        let text = "
plugins:
  - name: 'A.esp'
    msg:
      - type: error
        sub:
          - 'not an entry'
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(rules.plugins[0].name, "A.esp");
        assert_eq!(rules.plugins[1].name, "B.esp");
    }

    #[test]
    fn tab_indentation_parses_entries_and_block_lists()
    {
        let text = "plugins:\n\t- name: 'A.esp'\n\t  after:\n\t    - 'B.esp'\n";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].after, vec!["B.esp".to_string()]);
    }

    #[test]
    fn flow_lists_keep_commas_inside_quoted_items()
    {
        let text = "plugins:\n  - name: 'A.esp'\n    after: ['B, C.esp', \"D,E.esp\"]\n";
        let rules = parse_loot_rules(text);
        assert_eq!(
            rules.plugins[0].after,
            vec!["B, C.esp".to_string(), "D,E.esp".to_string()]
        );
    }

    #[test]
    fn empty_flow_lists_add_no_items()
    {
        let text = "
plugins:
  - name: 'A.esp'
    after: []
    before: [ ]
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert!(rules.plugins[0].after.is_empty());
        assert!(rules.plugins[0].before.is_empty());
        assert_eq!(rules.plugins[1].name, "B.esp");
    }

    #[test]
    fn double_quoted_hashes_and_trailing_comments_parse()
    {
        let text = "plugins:\n  - name: \"Plugin#2.esp\" # noted\n    after: [\"A#B.esp\"]\n";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins[0].name, "Plugin#2.esp");
        assert_eq!(rules.plugins[0].after, vec!["A#B.esp".to_string()]);
    }

    #[test]
    fn indentationless_block_lists_stay_with_their_entry()
    {
        // YAML allows a block sequence at its key's own indentation, a shape
        // hand-written userlists use; the items are list content, not entries.
        let text = "
plugins:
  - name: 'A.esp'
    after:
    - 'B.esp'
    - 'C.esp'
  - name: 'D.esp'
    before:
    - 'E.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(
            rules.plugins[0].after,
            vec!["B.esp".to_string(), "C.esp".to_string()]
        );
        assert_eq!(rules.plugins[1].name, "D.esp");
        assert_eq!(rules.plugins[1].before, vec!["E.esp".to_string()]);
    }

    #[test]
    fn indentationless_ignored_lists_do_not_create_entries()
    {
        let text = "
plugins:
  - name: 'A.esp'
    msg:
    - type: warn
      content: 'needs a patch'
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(rules.plugins[0].name, "A.esp");
        assert!(rules.plugins[0].after.is_empty());
        assert_eq!(rules.plugins[1].name, "B.esp");
    }
}
