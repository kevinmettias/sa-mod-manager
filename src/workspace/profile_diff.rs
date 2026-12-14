use crate::prelude::*;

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

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileDiffReport
{
    pub(crate) left: String,
    pub(crate) right: String,
    pub(crate) left_mods: usize,
    pub(crate) right_mods: usize,
    pub(crate) left_enabled: usize,
    pub(crate) right_enabled: usize,
    pub(crate) only_left: Vec<DiffModEntry>,
    pub(crate) only_right: Vec<DiffModEntry>,
    pub(crate) enabled_changes: Vec<EnabledChange>,
    pub(crate) load_order_changes: Vec<LoadOrderChange>,
    pub(crate) relative_order_changes: Vec<RelativeOrderChange>,
    pub(crate) order_rule_changes: Vec<OrderRuleChange>,
}

impl ProfileDiffReport
{
    pub(crate) fn has_differences(&self) -> bool
    {
        return !self.only_left.is_empty()
            || !self.only_right.is_empty()
            || !self.enabled_changes.is_empty()
            || !self.load_order_changes.is_empty()
            || !self.relative_order_changes.is_empty()
            || !self.order_rule_changes.is_empty();
    }
}

/// Compare two profiles by mod id: membership, enabled state, raw load order,
/// the rank among mods both profiles enable, relative order flips, and
/// profile-scoped ordering rules.
pub(crate) fn collect_profile_diff(
    game_root: &Path,
    left_name: &str,
    right_name: &str,
) -> Result<ProfileDiffReport, AppError>
{
    let left = load_profile_for_edit(game_root, left_name)?;
    let right = load_profile_for_edit(game_root, right_name)?;
    let left_by_id = mods_by_id(&left);
    let right_by_id = mods_by_id(&right);

    let only_left = left_by_id
        .values()
        .filter(|entry| !right_by_id.contains_key(entry.id.as_str()))
        .map(|entry| summary_line(entry))
        .collect();
    let only_right = right_by_id
        .values()
        .filter(|entry| !left_by_id.contains_key(entry.id.as_str()))
        .map(|entry| summary_line(entry))
        .collect();

    let mut enabled_changes = Vec::new();
    let mut load_order_changes = Vec::new();
    for (id, left_entry) in &left_by_id
    {
        let Some(right_entry) = right_by_id.get(id) else
        {
            continue;
        };
        if left_entry.enabled != right_entry.enabled
        {
            enabled_changes.push(EnabledChange {
                id: id.to_string(),
                left: left_entry.enabled,
                right: right_entry.enabled,
            });
        }
        // A disabled mod's number never decides a load order; report it only
        // when one side actually loads it.
        // condition-shape: allow: the operands state the one rule load-order reporting follows; a name would restate the rule
        if left_entry.load_order != right_entry.load_order
            && (left_entry.enabled || right_entry.enabled)
        {
            load_order_changes.push(LoadOrderChange {
                id: id.to_string(),
                left: left_entry.load_order,
                right: right_entry.load_order,
                left_rank: None,
                right_rank: None,
            });
        }
    }
    enabled_changes.sort_by(|left, right| left.id.cmp(&right.id));
    load_order_changes.sort_by(|left, right| left.id.cmp(&right.id));

    let common_enabled = common_enabled_ids(&left_by_id, &right_by_id);
    let left_rank = rank_map(&common_enabled, &left_by_id);
    let right_rank = rank_map(&common_enabled, &right_by_id);
    for change in &mut load_order_changes
    {
        change.left_rank = left_rank.get(change.id.as_str()).copied();
        change.right_rank = right_rank.get(change.id.as_str()).copied();
    }

    let relative_order_changes = relative_order_changes(&common_enabled, &left_by_id, &right_by_id);
    let order_rule_changes = order_rule_changes(&left, &right);
    return Ok(ProfileDiffReport {
        left: left_name.to_string(),
        right: right_name.to_string(),
        left_mods: left.mods.len(),
        right_mods: right.mods.len(),
        left_enabled: left.mods.iter().filter(|entry| entry.enabled).count(),
        right_enabled: right.mods.iter().filter(|entry| entry.enabled).count(),
        only_left: sorted_summaries(only_left),
        only_right: sorted_summaries(only_right),
        enabled_changes,
        load_order_changes,
        relative_order_changes,
        order_rule_changes,
    });
}

fn mods_by_id(profile: &ProfileJson) -> BTreeMap<&str, &ProfileModEntry>
{
    let mut by_id = BTreeMap::new();
    for entry in &profile.mods
    {
        by_id.insert(entry.id.as_str(), entry);
    }
    return by_id;
}

const RELATIVE_ORDER_SAMPLE_LIMIT: usize = 40;

fn summary_line(entry: &ProfileModEntry) -> DiffModEntry
{
    return DiffModEntry {
        id: entry.id.clone(),
        enabled: entry.enabled,
        load_order: entry.load_order,
    };
}

/// Ids enabled in both profiles, ordered the way each profile's sorted
/// `(load_order, id)` put them. Used for rank and pair comparisons.
fn common_enabled_ids(
    left: &BTreeMap<&str, &ProfileModEntry>,
    right: &BTreeMap<&str, &ProfileModEntry>,
) -> Vec<String>
{
    let mut ids: Vec<String> = left
        .iter()
        .filter(|(id, entry)| entry.enabled && right.get(*id).is_some_and(|other| other.enabled))
        .map(|(id, _)| id.to_string())
        .collect();
    ids.sort_by(|left_id, right_id| {
        let left_a = left.get(left_id.as_str()).expect("the id came from the left map");
        let left_b = left.get(right_id.as_str()).expect("the id came from the left map");
        left_a
            .load_order
            .cmp(&left_b.load_order)
            .then_with(|| left_a.id.cmp(&left_b.id))
    });
    return ids;
}

fn rank_map(
    ids: &[String],
    by_id: &BTreeMap<&str, &ProfileModEntry>,
) -> BTreeMap<String, usize>
{
    let mut ordered: Vec<&str> = ids.iter().map(String::as_str).collect();
    ordered.sort_by(|first_id, second_id| {
        let left = by_id.get(first_id).expect("rank input comes from the same profile");
        let right = by_id.get(second_id).expect("rank input comes from the same profile");
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return ordered
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id.to_string(), index + 1))
        .collect();
}

fn relative_order_changes(
    ids: &[String],
    left: &BTreeMap<&str, &ProfileModEntry>,
    right: &BTreeMap<&str, &ProfileModEntry>,
) -> Vec<RelativeOrderChange>
{
    let mut changes = Vec::new();
    for first_index in 0..ids.len()
    {
        for second_index in (first_index + 1)..ids.len()
        {
            let first = &ids[first_index];
            let second = &ids[second_index];
            let left_first = left.get(first.as_str()).expect("the id came from the left map");
            let left_second = left.get(second.as_str()).expect("the id came from the left map");
            let right_first = right.get(first.as_str()).expect("the id came from the right map");
            let right_second = right.get(second.as_str()).expect("the id came from the right map");
            let left_before = order_key(left_first) < order_key(left_second);
            let right_before = order_key(right_first) < order_key(right_second);
            if left_before != right_before
            {
                changes.push(RelativeOrderChange {
                    first: first.clone(),
                    second: second.clone(),
                    left_first_before_second: left_before,
                    right_first_before_second: right_before,
                });
            }
        }
    }
    return changes;
}

fn order_key(entry: &ProfileModEntry) -> OrderKey<'_>
{
    return OrderKey {
        load_order: entry.load_order,
        id: entry.id.as_str(),
    };
}

fn order_rule_changes(left: &ProfileJson, right: &ProfileJson) -> Vec<OrderRuleChange>
{
    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
    for rule in left.load_order_rules.iter().chain(&right.load_order_rules)
    {
        keys.insert((rule.before.clone(), rule.after.clone()));
    }
    let mut changes = Vec::new();
    for (before, after) in keys
    {
        let left_has = is_rule_present(&left.load_order_rules, &before, &after);
        let right_has = is_rule_present(&right.load_order_rules, &before, &after);
        if left_has != right_has
        {
            changes.push(OrderRuleChange {
                before,
                after,
                left: left_has,
                right: right_has,
            });
        }
    }
    return changes;
}

/// The order a profile loads a mod in: its number, then its id as the tie.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct OrderKey<'a>
{
    load_order: i32,
    id: &'a str,
}

fn is_rule_present(rules: &[ProfileOrderRule], before: &str, after: &str) -> bool
{
    return rules
        .iter()
        .any(|rule| rule.before == before && rule.after == after);
}

fn sorted_summaries(mut entries: Vec<DiffModEntry>) -> Vec<DiffModEntry>
{
    entries.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return entries;
}

/// Text rendering for the CLI. The JSON report carries every row; this view
/// caps the pair list because a large reshuffle can flip hundreds of pairs.
pub(crate) fn render_profile_diff(report: &ProfileDiffReport) -> String
{
    let mut rows = vec![
        format!("profile diff: {} -> {}", report.left, report.right),
        format!(
            "mods: {} ({} enabled) -> {} ({} enabled)",
            report.left_mods, report.left_enabled, report.right_mods, report.right_enabled
        ),
    ];
    if !report.has_differences()
    {
        rows.push("identical mod membership, enabled state and load order".to_string());
        return rows.join("\n");
    }
    let only_left = render_mod_entries("only in left", &report.only_left);
    rows.extend(only_left);
    let only_right = render_mod_entries("only in right", &report.only_right);
    rows.extend(only_right);
    if !report.enabled_changes.is_empty()
    {
        rows.push(format!("enabled state differs ({}):", report.enabled_changes.len()));
        for change in &report.enabled_changes
        {
            rows.push(format!(
                "  {}: left {}, right {}",
                change.id,
                on_off(change.left),
                on_off(change.right)
            ));
        }
    }
    if !report.load_order_changes.is_empty()
    {
        rows.push(format!("load order differs ({}):", report.load_order_changes.len()));
        for change in &report.load_order_changes
        {
            rows.push(format!(
                "  {}: {} -> {}{}",
                change.id,
                change.left,
                change.right,
                rank_suffix(change.left_rank, change.right_rank)
            ));
        }
    }
    if !report.relative_order_changes.is_empty()
    {
        rows.push(format!(
            "relative order flips ({}):",
            report.relative_order_changes.len()
        ));
        let limit = RELATIVE_ORDER_SAMPLE_LIMIT;
        for change in report.relative_order_changes.iter().take(limit)
        {
            rows.push(format!(
                "  {} / {}: left {}, right {}",
                change.first,
                change.second,
                before_after(change.left_first_before_second),
                before_after(change.right_first_before_second)
            ));
        }
        let remaining = report.relative_order_changes.len().saturating_sub(limit);
        if remaining > 0
        {
            rows.push(format!("  (+{remaining} more; use --json for all)"));
        }
    }
    if !report.order_rule_changes.is_empty()
    {
        rows.push(format!("order rules differ ({}):", report.order_rule_changes.len()));
        for change in &report.order_rule_changes
        {
            let place = match (change.left, change.right)
            {
                (true, false) => "only in left",
                (false, true) => "only in right",
                _ => "in both",
            };
            rows.push(format!(
                "  {} before {}: {place}",
                change.before, change.after
            ));
        }
    }
    return rows.join("\n");
}
fn render_mod_entries(label: &str, entries: &[DiffModEntry]) -> Vec<String>
{
    if entries.is_empty()
    {
        return Vec::new();
    }
    let mut rows = vec![format!("{label} ({}):", entries.len())];
    for entry in entries
    {
        rows.push(format!(
            "  {}  order {}  {}",
            entry.id,
            entry.load_order,
            on_off(entry.enabled)
        ));
    }
    return rows;
}

fn on_off(value: bool) -> &'static str
{
    return if value { "on" } else { "off" };
}

fn rank_suffix(left: Option<usize>, right: Option<usize>) -> String
{
    return match (left, right)
    {
        (Some(left), Some(right)) => format!(" (rank {left} -> {right})"),
        _ => String::new(),
    };
}

fn before_after(first_before_second: bool) -> &'static str
{
    return if first_before_second
    {
        "first before second"
    }
    else
    {
        "second before first"
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    use std::env;

    fn fixture_entry(id: &str, enabled: FixtureEnabled, order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: enabled.is_enabled(),
            load_order: order,
            config: PathBuf::from(format!("mods/{id}/mod.json")),
            root_overrides: BTreeMap::new(),
        };
    }

    #[derive(Clone, Copy)]
    enum FixtureEnabled
    {
        Yes,
        No,
    }

    impl FixtureEnabled
    {
        fn is_enabled(self) -> bool
        {
            return matches!(self, FixtureEnabled::Yes);
        }
    }

    #[test]
    fn reports_membership_enabled_and_order_changes()
    {
        let root = fixture_root("changes");
        write_profile(
            &root,
            "left",
            vec![
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("shared", FixtureEnabled::Yes, 10),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("left-only", FixtureEnabled::Yes, 20),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("toggle", FixtureEnabled::Yes, 30),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("first", FixtureEnabled::Yes, 40),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("second", FixtureEnabled::Yes, 50),
            ],
        );
        write_profile(
            &root,
            "right",
            vec![
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("shared", FixtureEnabled::Yes, 15),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("right-only", FixtureEnabled::No, 25),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("toggle", FixtureEnabled::No, 30),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("first", FixtureEnabled::Yes, 60),
                // literal: allow: the fixture value is the specimen under judgment
                fixture_entry("second", FixtureEnabled::Yes, 55),
            ],
        );
        let report = collect_profile_diff(&root, "left", "right").fixture("diff");
        assert_eq!(report.only_left.len(), 1);
        assert_eq!(report.only_left[0].id, "left-only");
        assert_eq!(report.only_right.len(), 1);
        assert_eq!(report.only_right[0].id, "right-only");
        assert_eq!(report.enabled_changes.len(), 1);
        assert_eq!(report.enabled_changes[0].id, "toggle");
        let shared = report
            .load_order_changes
            .iter()
            .find(|change| change.id == "shared")
            .fixture("shared order change");
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(shared.left, 10);
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(shared.right, 15);
        assert_eq!(report.relative_order_changes.len(), 1);
        assert_eq!(report.relative_order_changes[0].first, "first");
        assert_eq!(report.relative_order_changes[0].second, "second");
        assert!(report.has_differences());
        let text = render_profile_diff(&report);
        assert!(text.contains("only in left (1)"), "{text}");
        assert!(text.contains("load order differs"), "{text}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn identical_profiles_report_no_differences()
    {
        let root = fixture_root("same");
        // literal: allow: the fixture value is the specimen under judgment
        let mods = vec![fixture_entry("a", FixtureEnabled::Yes, 10), fixture_entry("b", FixtureEnabled::No, 20)];
        write_profile(&root, "left", mods.clone());
        write_profile(&root, "right", mods);
        let report = collect_profile_diff(&root, "left", "right").fixture("diff");
        assert!(!report.has_differences());
        assert!(render_profile_diff(&report).contains("identical"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-diff-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("profiles"))
            .fixture("create profiles directory");
        return root;
    }

    fn write_profile(root: &Path, name: &str, mods: Vec<ProfileModEntry>)
    {
        let profile = ProfileJson {
            name: name.to_string(),
            mods,
            ..Default::default()
        };
        write_profile_json(root, &profile).fixture("write profile");
    }
}
