//! The row types a profile diff report lists: one-sided mods, enabled, load-order, relative-order and order-rule changes.

use super::Serialize;

/// One profile mod as it appears in a diff row.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DiffModEntry
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) load_order: i32,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EnabledChange
{
    pub(crate) id: String,
    pub(crate) left: bool,
    pub(crate) right: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LoadOrderChange
{
    pub(crate) id: String,
    pub(crate) left: i32,
    pub(crate) right: i32,
    /// Position among the mods enabled in both profiles, 1-based. Absent when
    /// the mod is disabled in one profile, because then it has no position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) left_rank: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) right_rank: Option<usize>,
}

/// Two mods enabled in both profiles whose relative order flipped.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct RelativeOrderChange
{
    pub(crate) first: String,
    pub(crate) second: String,
    pub(crate) left_first_before_second: bool,
    pub(crate) right_first_before_second: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct OrderRuleChange
{
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) left: bool,
    pub(crate) right: bool,
}
