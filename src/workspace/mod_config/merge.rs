//! Merging a re-imported or restored mod.json with the user's existing one: user-owned fields, options, notes and install roots.

use super::{BTreeMap, BTreeSet, RootRefresh, AppError, is_planner_root, is_same_install_root, root_text, root_source_key, root_map, planner_root_per_source, SplitRootLookup, enclosing_split_root, renamed_wrapper_root};

/// Fields a human owns after import: re-importing a newer package must not
/// silently reset them. Unknown keys are also preserved so hand-added metadata
/// (requires/conflicts/source_url) survives.
pub(super) const USER_OWNED_MOD_KEYS: [&str; 13] = [
    "enabled",
    "default_load_order",
    "review",
    "source_url",
    "requires",
    "conflicts",
    "priority_above",
    "removals",
    "package_id",
    "version",
    "update_source",
    "update_policy",
    "game_compatibility",
];

/// Merge one field of one install root. Routing fields (`target`, `kind`) are
/// planner-owned while they still match the previous planner snapshot (or when
/// the caller explicitly refreshes); everything else, and any hand edit, is
/// kept and reported.
pub(super) struct RootMergeContext<'a>
{
    pub(super) source: &'a str,
    pub(super) planner_snapshot: Option<&'a serde_json::Value>,
    pub(super) refresh_roots: bool,
    pub(super) notes: &'a mut Vec<String>,
}

/// The prior roots and the snapshot a user-added root is recognised against.
pub(super) struct AddedRootsContext<'a>
{
    pub(super) old_roots: &'a [&'a serde_json::Value],
    pub(super) snapshot: &'a [serde_json::Value],
    pub(super) planner_roots: &'a BTreeMap<String, usize>,
    pub(super) consumed: &'a BTreeSet<usize>,
}

/// Merge human-owned fields into the generated config and serialize it.
/// The merged config's text, and each root the planner split into parts as
/// (part source, previous root source).
pub(super) fn merged_config_text(
    existing: &serde_json::Value,
    generated: serde_json::Value,
    refresh_roots: RootRefresh,
) -> Result<(String, Vec<(String, String)>), AppError>
{
    let merging = merge_mod_config(existing, generated, refresh_roots);
    let merged = merging.value;
    for note in &merging.notes
    {
        crate::progressln!("preserved: {note}");
    }
    let text = serde_json::to_string_pretty(&merged)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")))?;
    return Ok((text, merging.splits));
}

/// The mod.json a version rollback writes: the captured version's
/// package-derived fields (roots, options, release version) with the user's
/// current decisions (review, update source, enabled, requires...) kept, as
/// an import of that version would keep them. Roots are refreshed from the
/// captured copy because they describe the captured source. Also returns each
/// restored root that replaced a current one (a part of a split root, a root
/// under the captured version's wrapper folder) as (restored, current), for
/// the profiles' switches to follow once the rollback is committed.
pub(crate) fn merge_restored_mod_config(
    current: &serde_json::Value,
    captured: serde_json::Value,
) -> RestoredModConfig
{
    let merging = merge_mod_config(current, captured, RootRefresh::Refresh);
    return RestoredModConfig { value: merging.value, replaced_roots: merging.splits };
}

/// A version rollback's mod.json and the roots that change name with it.
pub(crate) struct RestoredModConfig
{
    pub(crate) value: serde_json::Value,
    /// Each restored root that replaced a current one, as (restored, current).
    pub(crate) replaced_roots: Vec<(String, String)>,
}

/// Carry over each root the planner never generated: the fresh plan cannot
/// know it, and only a file with the snapshot can tell.
pub(super) fn carry_user_added_roots(
    context: AddedRootsContext<'_>,
    roots: &mut Vec<serde_json::Value>,
    notes: &mut Vec<String>,
)
{
    for (index, old_root) in context.old_roots.iter().enumerate()
    {
        // condition-shape: allow: the operands enumerate the ways an old root is already accounted for; the enumeration is the definition
        if context.consumed.contains(&index)
            || is_planner_root(old_root, index, context.snapshot, context.planner_roots)
            // condition-operand: allow: the operand is one yes-or-no question about the roots list, not a pipeline in need of a name
            || roots.iter().any(|root| is_same_install_root(root, old_root))
        {
            continue;
        }
        notes.push(format!(
            "kept the install root you added: {} -> {}",
            root_text(old_root, "source"),
            root_text(old_root, "target")
        ));
        roots.push((*old_root).clone());
    }
}

pub(super) fn merge_root_field(
    object: &mut serde_json::Map<String, serde_json::Value>,
    old_root: &serde_json::Value,
    field: &str,
    context: &mut RootMergeContext<'_>,
)
{
    let Some(value) = old_root.get(field) else {
        return;
    };
    let snapshot_matches = context
        .planner_snapshot
        .and_then(|generated| generated.get(field))
        .map(|generated| generated == value)
        .unwrap_or(false);
    if context.refresh_roots || snapshot_matches
    {
        if object.get(field) != Some(value)
        {
            context
                .notes
                .push(format!("{}.{field} refreshed by the planner", context.source));
        }
        return;
    }
    let changed = object.get(field) != Some(value);
    object.insert(field.to_string(), value.clone());
    if changed
    {
        context.notes.push(format!(
            "{}.{field} kept from the previous import",
            context.source
        ));
    }
}

pub(super) struct MergedModConfig
{
    pub(super) value: serde_json::Value,
    pub(super) notes: Vec<String>,
    /// Fresh roots that are parts of a previous root the planner split, as
    /// (part source, previous root source).
    pub(super) splits: Vec<(String, String)>,
}

pub(super) fn merge_mod_config(
    existing: &serde_json::Value,
    generated: serde_json::Value,
    refresh_roots: RootRefresh,
) -> MergedModConfig
{
    let refresh_roots = refresh_roots.is_refreshing();
    let mut notes = Vec::new();
    let mut splits: Vec<(String, String)> = Vec::new();
    let (Some(old), Some(new)) = (existing.as_object(), generated.as_object()) else {
        return MergedModConfig { value: generated, notes, splits: Vec::new() };
    };
    let mut merged = new.clone();
    let shape_changed = old.get("shape") != new.get("shape");
    for key in USER_OWNED_MOD_KEYS
    {
        if key == "review" && shape_changed
        {
            notes.push("package shape changed; review state reset".to_string());
            continue;
        }
        if let Some(value) = old.get(key)
        {
            merged.insert(key.to_string(), value.clone());
        }
    }
    for (key, value) in old
    {
        if !merged.contains_key(key)
        {
            merged.insert(key.clone(), value.clone());
        }
    }

    // Detected options can grow or shrink between versions. `generated_options`
    // records what the last import detected: when the old list still matches
    // it, the options are planner-owned and the fresh detection replaces them
    // (stale values do not linger). Anything else includes a hand edit and is
    // unioned so it survives.
    let old_options: Vec<serde_json::Value> = old
        .get("available_options")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let old_generated: Vec<serde_json::Value> = old
        .get("generated_options")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    // `--refresh-roots` is the explicit opt-in for adopting planner corrections,
    // including dropping option values the current analysis no longer detects.
    let has_hand_edit = old_options != old_generated && !refresh_roots;
    if has_hand_edit
        && let Some(options) = merged
            .get_mut("available_options")
            .and_then(serde_json::Value::as_array_mut)
    {
        for option in old_options
        {
            if !options.contains(&option)
            {
                options.push(option);
            }
        }
    }

    // Notes mix analysis output (context hints, risks, readme insights) with
    // hand edits. `generated_notes` records what the last import's analysis
    // produced: analysis notes that still match it are replaced by the fresh
    // set (stale detections do not linger), while a note the snapshot does not
    // contain was written by hand and survives. A file written before the
    // snapshot existed keeps the old union behavior so no user text is lost,
    // and `--refresh-roots` adopts the fresh set outright.
    let old_generated_notes: Option<Vec<serde_json::Value>> = old
        .get("generated_notes")
        .and_then(serde_json::Value::as_array)
        .cloned();
    if !refresh_roots
        && let Some(notes) = merged
            .get_mut("notes")
            .and_then(serde_json::Value::as_array_mut)
    {
        let old_notes: Vec<serde_json::Value> = old
            .get("notes")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        for note in old_notes
        {
            let stale = old_generated_notes
                .as_ref()
                .is_some_and(|snapshot| snapshot.contains(&note));
            // A file from before the snapshot existed may still carry analysis
            // notes from an older parser; those are recognisable by their
            // report prefix and the fresh analysis owns them now. Hand-written
            // notes do not start that way and survive.
            let legacy_analysis = old_generated_notes.is_none()
                && note
                    .as_str()
                    .is_some_and(|text| text.starts_with("readme "));
            if stale || legacy_analysis
            {
                continue;
            }
            if !notes.contains(&note)
            {
                notes.push(note);
            }
        }
    }

    // Merge install roots by source: the analysis owns which sources exist, but
    // the user owns each root's target/kind/enabled/optional.
    // The previous import recorded what the planner generated. A root that
    // still matches that snapshot is planner-owned, so a corrected planner may
    // refresh it; anything else (an older file without the snapshot, or a
    // hand-edited target/kind) stays exactly as the user left it.
    let fresh_sources: BTreeSet<String> = merged
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .map(|root| {
                    let source = root_text(root, "source");
                    root_source_key(source)
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(roots) = merged
        .get_mut("install_roots")
        .and_then(serde_json::Value::as_array_mut)
    {
        let old_roots: Vec<&serde_json::Value> = old
            .get("install_roots")
            .and_then(serde_json::Value::as_array)
            .map(|roots| roots.iter().collect())
            .unwrap_or_default();
        let old_generated = root_map(old.get("generated_roots"));
        let planner_roots = planner_root_per_source(&old_roots, &old_generated);
        let mut consumed: BTreeSet<usize> = BTreeSet::new();
        for root in roots.iter_mut()
        {
            let Some(object) = root.as_object_mut() else {
                continue;
            };
            let Some(source) = object
                .get("source")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
            else {
                continue;
            };
            // An update can re-case a folder or flip its slashes; on the
            // game's file system that is the same folder, so the settings
            // made for it still apply.
            let source_key = root_source_key(&source);
            let Some(&old_index) = planner_roots.get(&source_key) else {
                // A part of a previous root the planner now splits (`models`
                // out of the package root) keeps the user's choice for that
                // root: switched off, its parts stay off. So does a root an
                // update renamed with its wrapper folder.
                let lookup = SplitRootLookup {
                    old_roots: &old_roots,
                    snapshot: &old_generated,
                    planner_roots: &planner_roots,
                    fresh_sources: &fresh_sources,
                    part: &source_key,
                };
                let whole = enclosing_split_root(lookup).or_else(|| renamed_wrapper_root(lookup));
                let Some(whole) = whole else {
                    continue;
                };
                splits.push((source.clone(), root_text(whole, "source").to_string()));
                let mut context = RootMergeContext {
                    source: &source,
                    planner_snapshot: None,
                    refresh_roots: false,
                    notes: &mut notes,
                };
                for field in ["enabled", "optional"]
                {
                    merge_root_field(object, whole, field, &mut context);
                }
                continue;
            };
            let Some(&old_root) = old_roots.get(old_index) else {
                continue;
            };
            consumed.insert(old_index);
            let mut context = RootMergeContext {
                source: &source,
                planner_snapshot: old_generated.get(&source_key).copied(),
                refresh_roots: false,
                notes: &mut notes,
            };
            for field in ["enabled", "optional", "notes"]
            {
                merge_root_field(object, old_root, field, &mut context);
            }
            for field in ["target", "kind"]
            {
                context.refresh_roots = refresh_roots;
                merge_root_field(object, old_root, field, &mut context);
            }
        }
        // A root the planner never generated was added by the user (an
        // accepted readme proposal, a hand edit): the fresh plan cannot know
        // it, so it is carried over. Only a file with the snapshot can tell;
        // `--refresh-roots` adopts the planner's set, as its preview reports.
        if let Some(snapshot) = old.get("generated_roots").and_then(serde_json::Value::as_array)
            && !refresh_roots
        {
            carry_user_added_roots(
                AddedRootsContext {
                    old_roots: &old_roots,
                    snapshot,
                    planner_roots: &planner_roots,
                    consumed: &consumed,
                },
                roots,
                &mut notes,
            );
        }
    }
    return MergedModConfig { value: serde_json::Value::Object(merged), notes, splits };
}
