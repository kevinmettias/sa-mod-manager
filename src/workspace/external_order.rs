mod list_parsing;
mod profile_import;
mod profile_export;

pub(crate) use self::list_parsing::{ImportListEntry, parse_import_entries};
pub(crate) use self::profile_import::{ImportOrderOptions, import_profile_order};
pub(crate) use self::profile_export::export_profile_order;

/// The external ordered-list format. A marker means different things per
/// tool (MO2's `*` marks a foreign mod as enabled; Bethesda's `*` marks an
/// enabled plugin and an unprefixed line is disabled), so the format is
/// explicit rather than inferred from a single boolean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExternalOrderFormat
{
    /// First-to-last names, no activation markers.
    Plain,
    /// Mod Organizer 2 `modlist.txt`: top = highest priority, `+`/`-`/`*`.
    Mo2,
    /// Bethesda `plugins.txt`: `*` enabled, unprefixed disabled.
    Bethesda,
}

#[cfg(test)]
mod tests;
