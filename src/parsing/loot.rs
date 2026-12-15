mod merge;
mod parse_state;
mod anchors;
mod plugin_entries;
mod group_entries;
mod line_syntax;
mod value_syntax;

pub(crate) use self::merge::merge_loot_rules;
use self::parse_state::{Section, ListField, PendingList, ParseState};
use self::anchors::resolve_loot_anchors;
use self::plugin_entries::handle_plugin_line;
use self::group_entries::handle_group_line;
use self::line_syntax::{split_key, list_item, strip_comment, KeyLine};
use self::value_syntax::{flow_items, unquote_value};

use serde::Serialize;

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

/// Parse the small YAML subset LOOT uses for ordering rules: top-level
/// `plugins:` and `groups:` sequences, `name:`/`after:`/`before:`/`req:`/
/// `group:` keys, block lists and inline `[a, b]` lists, quoted scalars and
/// comments. Unknown keys are skipped with their nested lists.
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
        let indent = line.len().saturating_sub(line.trim_start().len());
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

#[cfg(test)]
mod tests;
