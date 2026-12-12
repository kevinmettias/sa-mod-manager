use crate::prelude::*;

/// Duplicate-detection ignores text shorter than this.
const MIN_DEDUP_TEXT_CHARS: usize = 4;
const PERCENT: f32 = 100.0;

/// The option selection a previously stored plan recorded, so a dry run or
/// re-import reproduces the same roots without re-passing `--include`.
/// `mod_id` is the id the import writes (an `--as` id when given): an update
/// archive is named for its release, not for the mod it updates, so looking
/// the selection up by the archive's own name would drop the user's options.
pub(crate) fn apply_stored_includes(
    includes: &mut BTreeSet<String>,
    game_root: &Path,
    mod_id: &str,
)
{
    if includes.is_empty()
    {
        *includes = stored_included_options(game_root, mod_id);
    }
}

fn stored_included_options(game_root: &Path, mod_id: &str) -> BTreeSet<String>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(mod_id)
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&path) else
    {
        return BTreeSet::new();
    };
    return config
        .included_options
        .into_iter()
        .map(|option| normalize_path(&option))
        .filter(|option| !option.is_empty())
        .collect();
}

pub(crate) fn write_mod_config_json(
    report: &PackageReport,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    return write_mod_config_json_with_source_mode(report, plan, None, RootRefresh::Keep);
}

/// `refresh_roots` re-applies the planner's targets/kinds even to roots that do
/// not match the recorded planner snapshot (including files written before the
/// snapshot existed). It is the explicit opt-in for adopting corrected routing;
/// enabled/optional/notes are still preserved.
pub(crate) fn write_mod_config_json_with_source_mode(
    report: &PackageReport,
    plan: &InstallPlan,
    source_root: Option<&Path>,
    refresh_roots: RootRefresh,
) -> Result<(), AppError>
{
    let refresh_mode = refresh_roots;
    ensure_state(&plan.game_root)?;
    before_game_state_write(
        &plan.game_root,
        &format!("mod-config:{}", plan.package_id),
        StateWriteKind::Routine,
    )?;
    let dir = state_directory(&plan.game_root)
        .join("mods")
        .join(&plan.package_id);
    fs::create_dir_all(&dir)?;
    let config_path = dir.join("mod.json");
    let mut file: Vec<u8> = Vec::new();

    write_mod_config_header(&mut file, report, plan, source_root)?;
    write_mod_config_install_roots(&mut file, plan)?;
    writeln!(file, "  ],")?;
    // Snapshot of what the planner generated, so a later import can tell a
    // planner-owned root from a hand-edited one and refresh only the former.
    write_mod_config_generated_roots(&mut file, plan)?;
    write_mod_config_manual_payloads(&mut file, report, plan)?;
    write_mod_config_package_metadata(&mut file, report)?;
    write_mod_config_options(&mut file, report, plan)?;
    write_mod_config_readme_order(&mut file, report)?;
    write_mod_config_readme_conflicts(&mut file, report)?;
    write_mod_config_notes(&mut file, report)?;
    writeln!(file, "  ]")?;
    writeln!(file, "}}")?;
    let text = String::from_utf8(file)
        .map_err(|err| AppError::Tool(format!("mod json is not valid UTF-8: {err}")))?;
    let generated: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("generated mod json is invalid: {err}")))?;
    let existing = fs::read_to_string(&config_path)
        .ok()
        .and_then(|existing| serde_json::from_str::<serde_json::Value>(&existing).ok());
    let (final_text, splits) = match existing
    {
        Some(existing) => merged_config_text(&existing, generated, refresh_mode)?,
        None => (text, Vec::new()),
    };
    write_text_atomic(&config_path, &format!("{final_text}\n"))?;
    if !splits.is_empty()
        && let Err(err) = carry_split_root_settings(&plan.game_root, &plan.package_id, &splits)
    {
        log_warn!(
            "could not carry profile root settings to the parts of {}'s split roots: {err}",
            plan.package_id
        );
    }

    crate::progressln!("mod json: {}", config_path.display());
    return Ok(());
}

fn write_mod_config_header(
    file: &mut Vec<u8>,
    report: &PackageReport,
    plan: &InstallPlan,
    source_root: Option<&Path>,
) -> Result<(), AppError>
{
    writeln!(file, "{{")?;
    writeln!(file, "  \"version\": 1,")?;
    writeln!(file, "  \"id\": \"{}\",", json_escape(&plan.package_id))?;
    writeln!(
        file,
        "  \"name\": \"{}\",",
        json_escape(&plan.package_id.replace('_', " "))
    )?;
    writeln!(
        file,
        "  \"package\": \"{}\",",
        json_escape(&report.package.display().to_string())
    )?;
    if let Some(source_root) = source_root
    {
        writeln!(
            file,
            "  \"source_root\": \"{}\",",
            json_escape(&source_root.display().to_string())
        )?;
    }
    writeln!(file, "  \"enabled\": true,")?;
    writeln!(file, "  \"default_load_order\": 100,")?;
    if let Some(shape) = report.shape
    {
        writeln!(file, "  \"shape\": \"{}\",", shape.as_str())?;
        writeln!(
            file,
            "  \"review\": \"{}\",",
            if shape.needs_review() {
                "needs-review"
            } else {
                "auto"
            }
        )?;
    }
    writeln!(file, "  \"install_roots\": [")?;
    return Ok(());
}

/// Fields a human owns after import: re-importing a newer package must not
/// silently reset them. Unknown keys are also preserved so hand-added metadata
/// (requires/conflicts/source_url) survives.
const USER_OWNED_MOD_KEYS: [&str; 13] = [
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
struct RootMergeContext<'a>
{
    source: &'a str,
    planner_snapshot: Option<&'a serde_json::Value>,
    refresh_roots: bool,
    notes: &'a mut Vec<String>,
}

/// The prior roots and the snapshot a user-added root is recognised against.
struct AddedRootsContext<'a>
{
    old_roots: &'a [&'a serde_json::Value],
    snapshot: &'a [serde_json::Value],
    planner_roots: &'a BTreeMap<String, usize>,
    consumed: &'a BTreeSet<usize>,
}

/// Merge human-owned fields into the generated config and serialize it.
/// The merged config's text, and each root the planner split into parts as
/// (part source, previous root source).
fn merged_config_text(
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

fn carry_split_root_settings(
    game_root: &Path,
    mod_id: &str,
    splits: &[(String, String)],
) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("profiles")) else {
        return Ok(());
    };
    let wholes: BTreeSet<&str> = splits.iter().map(|(_, whole)| whole.as_str()).collect();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if path.extension().and_then(OsStr::to_str) != Some("json")
        {
            continue;
        }
        let Ok(mut profile) = read_profile_json(&path) else {
            continue;
        };
        let mut changed = false;
        for member in profile
            .mods
            .iter_mut()
            .filter(|member| member.id.eq_ignore_ascii_case(mod_id))
        {
            carry_split_into_member(member, splits);
            let before = member.root_overrides.len();
            member.root_overrides.retain(|key, setting| {
                return setting.target.is_some() || !wholes.iter().any(|whole| same_game_path(key, whole));
            });
            changed |= member.root_overrides.len() != before;
        }
        if changed
        {
            write_profile_json_file(&path, game_root, &profile)?;
        }
    }
    return Ok(());
}

/// A re-import that splits a root into parts (`models` out of the package
/// root) leaves each profile's setting for the previous root naming a root the
/// mod no longer has. Its switch moves to the parts that have no setting of
/// their own. A setting that also retargeted the root stays where it is (a
/// retarget does not carry to parts), so preflight still names it.
/// Copy a whole root's recorded on/off choice onto each part that replaced it.
fn carry_split_into_member(member: &mut ProfileModEntry, splits: &[(String, String)])
{
    for (part, whole) in splits
    {
        let Some(enabled) = ProfileRootOverride::for_root(&member.root_overrides, whole)
            .and_then(|setting| setting.enabled)
        else
        {
            continue;
        };
        if ProfileRootOverride::for_root(&member.root_overrides, part).is_none()
        {
            member.root_overrides.insert(
                part.clone(),
                ProfileRootOverride {
                    enabled: Some(enabled),
                    target: None,
                },
            );
        }
    }
}

/// The mod.json a version rollback writes: the captured version's
/// package-derived fields (roots, options, release version) with the user's
/// current decisions (review, update source, enabled, requires...) kept, as
/// an import of that version would keep them. Roots are refreshed from the
/// captured copy because they describe the captured source.
pub(crate) fn merge_restored_mod_config(
    current: &serde_json::Value,
    captured: serde_json::Value,
) -> serde_json::Value
{
    return merge_mod_config(current, captured, RootRefresh::Refresh).value;
}

/// Carry over each root the planner never generated: the fresh plan cannot
/// know it, and only a file with the snapshot can tell.
fn carry_user_added_roots(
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
            || roots.iter().any(|root| same_install_root(root, old_root))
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

fn merge_root_field(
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

struct MergedModConfig
{
    value: serde_json::Value,
    notes: Vec<String>,
    /// Fresh roots that are parts of a previous root the planner split, as
    /// (part source, previous root source).
    splits: Vec<(String, String)>,
}

fn root_map(
    roots: Option<&serde_json::Value>,
) -> BTreeMap<String, &serde_json::Value>
{
    return roots
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter_map(|root| {
                    root.get("source")
                        .and_then(serde_json::Value::as_str)
                        .map(|source| (root_source_key(source), root))
                })
                .collect()
        })
        .unwrap_or_default();
}

fn merge_mod_config(
    existing: &serde_json::Value,
    generated: serde_json::Value,
    refresh_roots: RootRefresh,
) -> MergedModConfig
{
    let refresh_roots = refresh_roots.refreshes();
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
    let old_notes: Vec<serde_json::Value> = old
        .get("notes")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let old_generated_notes: Option<Vec<serde_json::Value>> = old
        .get("generated_notes")
        .and_then(serde_json::Value::as_array)
        .cloned();
    if !refresh_roots
        && let Some(notes) = merged
            .get_mut("notes")
            .and_then(serde_json::Value::as_array_mut)
    {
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
    let old_roots: Vec<&serde_json::Value> = old
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .map(|roots| roots.iter().collect())
        .unwrap_or_default();
    // The previous import recorded what the planner generated. A root that
    // still matches that snapshot is planner-owned, so a corrected planner may
    // refresh it; anything else (an older file without the snapshot, or a
    // hand-edited target/kind) stays exactly as the user left it.
    let old_generated = root_map(old.get("generated_roots"));
    let planner_roots = planner_root_per_source(&old_roots, &old_generated);
    let mut consumed: BTreeSet<usize> = BTreeSet::new();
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
                // root: switched off, its parts stay off.
                let whole = enclosing_split_root(SplitRootLookup {
                    old_roots: &old_roots,
                    snapshot: &old_generated,
                    planner_roots: &planner_roots,
                    fresh_sources: &fresh_sources,
                    part: &source_key,
                });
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
        if snapshot.get(&key).is_some_and(|generated| same_install_root(generated, root))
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
    if snapshot.iter().any(|generated| same_install_root(generated, root))
    {
        return true;
    }
    let source = root_text(root, "source");
    let generated_source = snapshot
        .iter()
        .any(|generated| {
            let generated_source = root_text(generated, "source");
            same_game_path(generated_source, source)
        });
    return generated_source && planner_roots.get(&root_source_key(source)) == Some(&index);
}

/// A root source's identity: the folder it names on the game's file system,
/// whatever its case or slashes (as [`same_game_path`] compares).
fn root_source_key(source: &str) -> String
{
    return normalize_path(source).to_ascii_lowercase();
}

/// Two roots deploy the same thing: one source to one target as one kind.
fn same_install_root(left: &serde_json::Value, right: &serde_json::Value) -> bool
{
    return ["source", "target", "kind"]
        .iter()
        .all(|field| left.get(*field) == right.get(*field));
}

fn root_text<'a>(root: &'a serde_json::Value, field: &str) -> &'a str
{
    return root.get(field).and_then(serde_json::Value::as_str).unwrap_or("");
}
