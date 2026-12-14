//! The parser's position: current top-level section, open entry and the list a block item belongs to.

use super::split_key;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section
{
    Ignore,
    Plugins,
    Groups,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListField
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
pub(super) struct PendingList
{
    pub(super) field: ListField,
    pub(super) scope: usize,
}

/// Parser position shared across the per-section line handlers.
pub(super) struct ParseState
{
    pub(super) section: Section,
    pub(super) entry: Option<usize>,
    pub(super) entry_indent: usize,
    pub(super) pending: Option<PendingList>,
}

impl ParseState
{
    pub(super) fn new() -> Self
    {
        return ParseState {
            section: Section::Ignore,
            entry: None,
            entry_indent: 0,
            pending: None,
        };
    }

    pub(super) fn open_section(&mut self, content: &str)
    {
        self.section = section_for(content);
        self.entry = None;
        self.pending = None;
    }
}

pub(super) fn section_for(content: &str) -> Section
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
