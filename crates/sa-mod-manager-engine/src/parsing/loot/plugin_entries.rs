//! Building plugin rules from the lines of the `plugins:` section.

use super::{LootRules, ParseState, list_item, split_key, ListField, LootPluginRule, KeyLine, PendingList, unquote_value, flow_items};

pub(super) fn handle_plugin_line(rules: &mut LootRules, state: &mut ParseState, content: &str, indent: usize)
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
                if let Some(plugin) = rules.plugins.get_mut(open.scope)
                {
                    append_plugin_item(plugin, open.field, item);
                }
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
        let index = rules.plugins.len();
        let mut plugin = LootPluginRule::default();
        state.entry = Some(index);
        state.entry_indent = indent;
        let line = KeyLine { key, value };
        state.pending = plugin_key(&mut plugin, index, line);
        rules.plugins.push(plugin);
        return;
    }
    let (Some(index), true) = (state.entry, indent > state.entry_indent) else {
        return;
    };
    let Some((key, value)) = split_key(content) else {
        return;
    };
    let Some(plugin) = rules.plugins.get_mut(index) else {
        return;
    };
    let line = KeyLine { key, value };
    state.pending = plugin_key(plugin, index, line);
}

pub(super) fn plugin_key(plugin: &mut LootPluginRule, scope: usize, line: KeyLine<'_>) -> Option<PendingList>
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

pub(super) fn append_plugin_item(plugin: &mut LootPluginRule, field: ListField, item: &str)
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
