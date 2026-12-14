fn merge_mod_config(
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
            consumed.insert(old_index);
            let old_root = old_roots[old_index];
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

/// The previous root each source's fresh root merges with. One source can
/// carry several roots (a user-added root deploying a folder the planner also
/// deploys elsewhere); the planner's is the one matching its snapshot, else
/// the first, since a config lists the planner's roots before added ones.
fn planner_root_per_source(
    old_roots: &[&serde_json::Value],
    snapshot: &BTreeMap<String, &serde_json::Value>,
) -> BTreeMap<String, usize>
{
    let mut chosen: BTreeMap<String, usize> = BTreeMap::new();
    // The planner's root exactly as it generated it.
    for (index, root) in old_roots.iter().enumerate()
    {
        let Some(source) = root.get("source").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let key = root_source_key(source);
        if snapshot.get(&key).is_some_and(|generated| is_same_install_root(generated, root))
        {
            chosen.entry(key).or_insert(index);
        }
    }
    // Otherwise, as hand-edited, the first root of its source.
    for (index, root) in old_roots.iter().enumerate()
    {
        if let Some(source) = root.get("source").and_then(serde_json::Value::as_str)
        {
            chosen.entry(root_source_key(source)).or_insert(index);
        }
    }
    return chosen;
}

/// Where to look for the previous root a fresh root is a part of.
#[derive(Clone, Copy)]
struct SplitRootLookup<'a>
{
    old_roots: &'a [&'a serde_json::Value],
    snapshot: &'a BTreeMap<String, &'a serde_json::Value>,
    planner_roots: &'a BTreeMap<String, usize>,
    fresh_sources: &'a BTreeSet<String>,
    /// The fresh root's source key.
    part: &'a str,
}

/// The nearest previous planner root that encloses a fresh root's source and
/// that the fresh plan no longer has: the fresh root is one of its parts.
fn enclosing_split_root<'a>(lookup: SplitRootLookup<'a>) -> Option<&'a serde_json::Value>
{
    let whole_package = |key: &str| key.is_empty() || key == ".";
    return lookup
        .planner_roots
        .iter()
        .filter(|(key, _)| {
            let encloses = whole_package(key) || lookup.part.starts_with(&format!("{key}/"));
            return encloses
                && !whole_package(lookup.part)
                && lookup.snapshot.contains_key(*key)
                && !lookup.fresh_sources.contains(*key);
        })
        .max_by_key(|(key, _)| if whole_package(key) { 0 } else { key.len() })
        .map(|(_, &index)| lookup.old_roots[index]);
}

/// The previous planner root a fresh one replaces when an update renamed the
/// package's wrapper folder (`Wrapped v1/scripts` is now `Wrapped v2/scripts`):
/// the same path below a first folder the fresh plan no longer has, matched
/// by exactly one previous root.
fn renamed_wrapper_root(lookup: SplitRootLookup<'_>) -> Option<&serde_json::Value>
{
    let (wrapper, rest) = lookup.part.split_once('/')?;
    let mut previous = lookup.planner_roots.iter().filter(|(key, _)| {
        let Some((old_wrapper, old_rest)) = key.split_once('/') else {
            return false;
        };
        let wrapper_prefix = format!("{old_wrapper}/");
        let wrapper_gone = !lookup.fresh_sources.iter().any(|fresh| fresh.starts_with(&wrapper_prefix));
        return old_wrapper != wrapper
            && old_rest == rest
            && wrapper_gone
            && lookup.snapshot.contains_key(*key);
    });
    let (_, &index) = previous.next()?;
    if previous.next().is_some()
    {
        return None;
    }
    return lookup.old_roots.get(index).copied();
}

/// Whether a previous root is the planner's: one it generated as written, or
/// the root its source's fresh root would merge with (a hand-edited planner
/// root whose source the planner no longer deploys).
fn is_planner_root(
    root: &serde_json::Value,
    index: usize,
    snapshot: &[serde_json::Value],
    planner_roots: &BTreeMap<String, usize>,
) -> bool
{
    if snapshot.iter().any(|generated| is_same_install_root(generated, root))
    {
        return true;
    }
    let source = root_text(root, "source");
    let generated_source = snapshot
        .iter()
        .any(|generated| {
            let generated_source = root_text(generated, "source");
            is_same_game_path(generated_source, source)
        });
    return generated_source && planner_roots.get(&root_source_key(source)) == Some(&index);
}

/// A root source's identity: the folder it names on the game's file system,
/// whatever its case or slashes (as [`is_same_game_path`] compares).
fn root_source_key(source: &str) -> String
{
    return normalize_path(source).to_ascii_lowercase();
}

/// Two roots deploy the same thing: one source to one target as one kind.
fn is_same_install_root(left: &serde_json::Value, right: &serde_json::Value) -> bool
{
    return ["source", "target", "kind"]
        .iter()
        .all(|field| left.get(*field) == right.get(*field));
}

fn root_text<'a>(root: &'a serde_json::Value, field: &str) -> &'a str
{
    return root.get(field).and_then(serde_json::Value::as_str).unwrap_or("");
}
