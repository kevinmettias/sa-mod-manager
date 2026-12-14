use crate::prelude::*;

/// Duplicate-detection ignores text shorter than this.
const MIN_DEDUP_TEXT_CHARS: usize = 4;
const PERCENT: f32 = 100.0;

/// The option selection a previously stored plan recorded, so a dry run or
/// re-import reproduces the same roots without re-passing `--include`.
/// `mod_id` is the id the import writes (an `--as` id when given): an update
/// archive is named for its release, not for the mod it updates, so looking
/// the selection up by the archive's own name would drop the user's options.
/// `available` are the options the package being imported has: a stored option
/// it names differently (below a renamed wrapper folder) follows to its new
/// name, or the update would select nothing and install nothing.
pub(crate) fn apply_stored_includes(
    includes: &mut BTreeSet<String>,
    game_root: &Path,
    mod_id: &str,
    available: &[String],
)
{
    if includes.is_empty()
    {
        *includes = stored_included_options(game_root, mod_id)
            .into_iter()
            .map(|stored| option_in_package(stored, available))
            .collect();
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

/// A stored option as the package being imported names it. One it still has
/// keeps its name. One below a wrapper folder the package no longer has
/// (`Opt v1/Option B`) is the single option with the same path below the
/// package's own (`Opt v2/Option B`). Anything else stays as stored, and the
/// plan then says it names nothing.
fn option_in_package(stored: String, available: &[String]) -> String
{
    let key = |path: &str| normalize_path(path).to_ascii_lowercase();
    let stored_key = key(&stored);
    if available.iter().any(|option| key(option) == stored_key)
    {
        return stored;
    }
    let Some((wrapper, rest)) = stored_key.split_once('/') else {
        return stored;
    };
    let wrapper_prefix = format!("{wrapper}/");
    if available.iter().any(|option| key(option).starts_with(&wrapper_prefix))
    {
        return stored;
    }
    let mut renamed = available
        .iter()
        .filter(|option| key(option).split_once('/').is_some_and(|(_, option_rest)| option_rest == rest));
    let (Some(option), None) = (renamed.next(), renamed.next()) else {
        return stored;
    };
    crate::progressln!("option `{stored}` is now `{option}` in this version");
    return option.clone();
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
    // Read as every mod.json reader does: one saved with a byte-order mark
    // read as no config here, and the new one replaced the user's fields.
    let existing = read_capped(&config_path, MAX_CONTROL_FILE_BYTES)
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
            if shape.is_review_required() {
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

pub(super) fn carry_split_root_settings(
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
            changed |= try_carry_split_into_member(member, splits);
            let before = member.root_overrides.len();
            member.root_overrides.retain(|key, setting| {
                return setting.target.is_some() || !wholes.iter().any(|whole| is_same_game_path(key, whole));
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
/// Returns whether a part received one: the profile must then be written,
/// even when the whole root's setting stays (it also retargeted the root).
fn try_carry_split_into_member(member: &mut ProfileModEntry, splits: &[(String, String)]) -> bool
{
    let mut carried = false;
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
            carried = true;
        }
    }
    return carried;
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
