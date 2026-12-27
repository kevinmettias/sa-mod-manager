//! Building group rules from the lines of the `groups:` section.

use super::{LootRules, ParseState, list_item, split_key, ListField, LootGroupRule, KeyLine, PendingList, unquote_value, flow_items};

pub(super) fn handle_group_line(rules: &mut LootRules, state: &mut ParseState, content: &str, indent: usize)
{
    if let Some(item) = list_item(content)
    {
        let entry_indent = state.entry_indent;
        if let Some(open) = state.pending.filter(|_| indent > entry_indent)
        {
            if split_key(item).is_none()
            {
                if let Some(group) = rules.groups.get_mut(open.scope)
                {
                    append_group_item(group, open.field, item);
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
        let index = rules.groups.len();
        let mut group = LootGroupRule::default();
        state.entry = Some(index);
        state.entry_indent = indent;
        let line = KeyLine { key, value };
        state.pending = group_key(&mut group, index, line);
        rules.groups.push(group);
        return;
    }
    let (Some(index), true) = (state.entry, indent > state.entry_indent) else {
        return;
    };
    let Some((key, value)) = split_key(content) else {
        return;
    };
    let Some(group) = rules.groups.get_mut(index) else {
        return;
    };
    let line = KeyLine { key, value };
    state.pending = group_key(group, index, line);
}

pub(super) fn group_key(group: &mut LootGroupRule, scope: usize, line: KeyLine<'_>) -> Option<PendingList>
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

pub(super) fn append_group_item(group: &mut LootGroupRule, field: ListField, item: &str)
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
