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
    let final_text = match existing
    {
        Some(existing) => merged_config_text(&existing, generated, refresh_mode)?,
        None => text,
    };
    write_text_atomic(&config_path, &format!("{final_text}\n"))?;

    crate::progressln!("mod json: {}", config_path.display());
    return Ok(());
}

/// Merge human-owned fields into the generated config and serialize it.
fn merged_config_text(
    existing: &serde_json::Value,
    generated: serde_json::Value,
    refresh_roots: RootRefresh,
) -> Result<String, AppError>
{
    let merging = merge_mod_config(existing, generated, refresh_roots);
    let merged = merging.value;
    for note in &merging.notes
    {
        crate::progressln!("preserved: {note}");
    }
    return serde_json::to_string_pretty(&merged)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")));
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
                        .map(|source| (source.to_string(), root))
                })
                .collect()
        })
        .unwrap_or_default();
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

struct MergedModConfig
{
    value: serde_json::Value,
    notes: Vec<String>,
}

fn merge_mod_config(
    existing: &serde_json::Value,
    generated: serde_json::Value,
    refresh_roots: RootRefresh,
) -> MergedModConfig
{
    let refresh_roots = refresh_roots.refreshes();
    let mut notes = Vec::new();
    let (Some(old), Some(new)) = (existing.as_object(), generated.as_object()) else {
        return MergedModConfig { value: generated, notes };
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
    let old_roots = root_map(old.get("install_roots"));
    // The previous import recorded what the planner generated. A root that
    // still matches that snapshot is planner-owned, so a corrected planner may
    // refresh it; anything else (an older file without the snapshot, or a
    // hand-edited target/kind) stays exactly as the user left it.
    let old_generated = root_map(old.get("generated_roots"));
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
            let Some(old_root) = old_roots.get(&source).copied() else {
                continue;
            };
            let mut context = RootMergeContext {
                source: &source,
                planner_snapshot: old_generated.get(&source).copied(),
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
    }
    return MergedModConfig { value: serde_json::Value::Object(merged), notes };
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

/// Update only the `review` state of an imported mod's `mod.json`, preserving
/// every other field (including hand edits). Used by the CLI and the UI to
/// approve a package whose shape requires review.
pub(crate) fn set_mod_config_review(
    game_root: &Path,
    mod_id: &str,
    review: &str,
) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read mod config {}", path.display()))?;
    let mut value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())))?;
    let Some(object) = value.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "mod json {} is not an object",
            path.display()
        )));
    };
    object.insert(
        "review".to_string(),
        serde_json::Value::String(review.to_string()),
    );
    let formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")))?;
    write_text_atomic(&path, &format!("{formatted}\n"))?;
    return Ok(path);
}

fn write_mod_config_install_roots(file: &mut Vec<u8>, plan: &InstallPlan) -> Result<(), AppError>
{
    for (idx, op) in plan.operations.iter().enumerate()
    {
        write_mod_config_install_root(file, plan, op, idx)?;
    }
    return Ok(());
}

fn write_mod_config_install_root(
    file: &mut Vec<u8>,
    plan: &InstallPlan,
    op: &InstallOperation,
    idx: usize,
) -> Result<(), AppError>
{
    writeln!(file, "    {{")?;
    writeln!(
        file,
        "      \"source\": \"{}\",",
        json_escape(&op.source_root)
    )?;
    let target = install_root_target(plan, op);
    writeln!(file, "      \"target\": \"{}\",", json_escape(&target))?;
    writeln!(file, "      \"kind\": \"{}\",", op.target_kind)?;
    writeln!(file, "      \"enabled\": true,")?;
    writeln!(file, "      \"optional\": {}", op.optional)?;
    write!(file, "    }}")?;
    let total_operations = plan.operations.len();
    return write_json_comma_or_newline(file, idx, total_operations);
}

/// Record the target the plan actually resolved (it is adapter-aware: GTA IV
/// routes ASI content to `plugins/`, overlays keep their folder, ...). Fall
/// back to the template only if the root is outside the game root, which
/// should not happen for a valid plan.
fn install_root_target(plan: &InstallPlan, op: &InstallOperation) -> String
{
    return match op.target_root.strip_prefix(&plan.game_root) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => normalize_path(&relative.display().to_string()),
        Err(_) => target_template(&op.target_kind, &plan.package_id),
    };
}

fn write_mod_config_generated_roots(
    file: &mut Vec<u8>,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    writeln!(file, "  \"generated_roots\": [")?;
    let total = plan.operations.len();
    for (idx, op) in plan.operations.iter().enumerate()
    {
        let target = install_root_target(plan, op);
        write!(
            file,
            "    {{\"source\": \"{}\", \"target\": \"{}\", \"kind\": \"{}\"}}",
            json_escape(&op.source_root),
            json_escape(&target),
            op.target_kind
        )?;
        write_json_comma_or_newline(file, idx, total)?;
    }
    writeln!(file, "  ],")?;
    return Ok(());
}

/// Manual steps the final plan does not already install. Analysis does not
/// know which readme rules the plan accepts; a file a planned operation
/// installs is not a manual step, so every consumer of the report filters it
/// here (mod config, import summary).
pub(crate) fn manual_payloads_not_planned<'a>(
    report: &'a PackageReport,
    plan: &InstallPlan,
) -> Vec<&'a ManualPayload>
{
    return report
        .manual_payloads
        .iter()
        .filter(|payload| !payload_is_planned(payload, plan))
        .collect();
}

fn payload_is_planned(payload: &ManualPayload, plan: &InstallPlan) -> bool
{
    // Save data is never materialized by an operation (copy-time guard), so it
    // stays a manual step even when a readme root names the folder.
    if payload.tool == "game saves"
    {
        return false;
    }
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    return plan.operations.iter().any(|operation| {
        let source = normalize_path(&operation.source_root).to_ascii_lowercase();
        source == "."
            || path == source
            || path.starts_with(&format!("{source}/"))
            // A synthesized folder entry is covered when the plan installs
            // some path inside it.
            || source.starts_with(&format!("{path}/"))
    });
}

fn write_mod_config_manual_payloads(
    file: &mut Vec<u8>,
    report: &PackageReport,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    let payloads = super::manual_steps::final_manual_payloads(report, plan);
    let total = payloads.len();
    writeln!(file, "  \"manual_payloads\": [")?;
    for (idx, payload) in payloads.into_iter().enumerate()
    {
        write!(
            file,
            "    {{\"path\": \"{}\", \"tool\": \"{}\", \"reason\": \"{}\"",
            json_escape(&payload.path),
            json_escape(&payload.tool),
            json_escape(&payload.reason)
        )?;
        if let Some(evidence) = &payload.readme_evidence
        {
            write!(
                file,
                ", \"readme_evidence\": \"{}\"",
                json_escape(evidence)
            )?;
        }
        if let Some(group) = &payload.choice_group
        {
            write!(file, ", \"choice_group\": \"{}\"", json_escape(group))?;
        }
        write!(file, "}}")?;
        write_json_comma_or_newline(file, idx, total)?;
    }
    writeln!(file, "  ],")?;
    return Ok(());
}

fn write_mod_config_package_metadata(
    file: &mut Vec<u8>,
    report: &PackageReport,
) -> Result<(), AppError>
{
    let text = serde_json::to_string(&report.package_metadata)
        .map_err(|err| AppError::Tool(format!("serialize package metadata: {err}")))?;
    // Declared manifests are structured data; one compact line keeps the
    // hand-written config readable while preserving every field.
    writeln!(file, "  \"package_metadata\": {text},")?;
    return Ok(());
}

fn write_json_comma_or_newline(
    file: &mut Vec<u8>,
    idx: usize,
    total: usize,
) -> Result<(), AppError>
{
    if idx + 1 != total
    {
        writeln!(file, ",")?;
    }
    else
    {
        writeln!(file)?;
    }
    return Ok(());
}

fn write_mod_config_options(file: &mut Vec<u8>, report: &PackageReport, plan: &InstallPlan) -> Result<(), AppError>
{
    // `generated_options` is the planner's snapshot: a re-import can replace
    // options that still match it (stale detections) while keeping hand edits,
    // exactly like `generated_roots`.
    write_json_string_array(file, "available_options", &report.option_groups)?;
    write_json_string_array(file, "generated_options", &report.option_groups)?;
    write_json_string_array(file, "included_options", &plan.included_options)?;
    return Ok(());
}

/// Readme `load after`/`load before` instructions become structured constraint
/// data, so the generic solver can use the author's own ordering statement
/// (with its line as evidence) instead of a hard-coded rule.
pub(crate) fn readme_order_entries(instructions: &[ReadmeInstruction]) -> Vec<ReadmeOrderEntry>
{
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut entries = Vec::new();
    for instruction in instructions
    {
        let kind = match instruction.action
        {
            ReadmeAction::LoadAfter => "after",
            ReadmeAction::LoadBefore => "before",
            _ => continue,
        };
        let Some(target) = instruction
            .target
            .as_deref()
            .map(str::trim)
            .filter(|target| !target.is_empty())
        else {
            continue;
        };
        if !seen.insert(format!("{kind}:{}", target.to_ascii_lowercase()))
        {
            continue;
        }
        entries.push(ReadmeOrderEntry {
            kind: kind.to_string(),
            target: target.to_string(),
            evidence: format!(
                "{} line {}: {}",
                instruction.source_readme, instruction.line_number, instruction.text
            ),
        });
    }
    return entries;
}

/// Readme lines that declare another mod incompatible become structured data,
/// so preflight can warn when the named mod is enabled next to this one.
pub(crate) fn readme_conflict_entries(instructions: &[ReadmeInstruction]) -> Vec<ReadmeConflictEntry>
{
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut entries = Vec::new();
    for instruction in instructions
    {
        if instruction.action != ReadmeAction::Conflict
        {
            continue;
        }
        let text = instruction.text.trim();
        if text.len() < MIN_DEDUP_TEXT_CHARS || !seen.insert(text.to_ascii_lowercase())
        {
            continue;
        }
        entries.push(ReadmeConflictEntry {
            text: text.to_string(),
            evidence: format!(
                "{} line {}",
                instruction.source_readme, instruction.line_number
            ),
        });
    }
    return entries;
}

fn write_mod_config_readme_conflicts(
    file: &mut Vec<u8>,
    report: &PackageReport,
) -> Result<(), AppError>
{
    let entries = readme_conflict_entries(&report.readme_instructions);
    let text = serde_json::to_string(&entries)
        .map_err(|err| AppError::Tool(format!("serialize readme conflicts: {err}")))?;
    if entries.is_empty()
    {
        writeln!(file, "  \"readme_conflicts\": [],")?;
    }
    else
    {
        writeln!(file, "  \"readme_conflicts\": {text},")?;
    }
    return Ok(());
}

fn write_mod_config_readme_order(
    file: &mut Vec<u8>,
    report: &PackageReport,
) -> Result<(), AppError>
{
    let entries = readme_order_entries(&report.readme_instructions);
    let text = serde_json::to_string(&entries)
        .map_err(|err| AppError::Tool(format!("serialize readme order: {err}")))?;
    if entries.is_empty()
    {
        writeln!(file, "  \"readme_order\": [],")?;
    }
    else
    {
        writeln!(file, "  \"readme_order\": {text},")?;
    }
    return Ok(());
}

fn write_json_string_array(
    file: &mut Vec<u8>,
    key: &str,
    values: &[String],
) -> Result<(), AppError>
{
    writeln!(file, "  \"{key}\": [")?;
    for (idx, value) in values.iter().enumerate()
    {
        write!(file, "    \"{}\"", json_escape(value))?;
        if idx + 1 != values.len()
        {
            writeln!(file, ",")?;
        }
        else
        {
            writeln!(file)?;
        }
    }
    writeln!(file, "  ],")?;
    return Ok(());
}

fn write_mod_config_notes(file: &mut Vec<u8>, report: &PackageReport) -> Result<(), AppError>
{
    // `generated_notes` is the planner's snapshot of this import's analysis:
    // the next import replaces notes that still match it and keeps hand-added
    // ones, exactly like `generated_options` and `generated_roots`.
    let notes = mod_config_notes(report);
    write_json_string_array(file, "generated_notes", &notes)?;
    writeln!(file, "  \"notes\": [")?;
    for (idx, note) in notes.iter().enumerate()
    {
        write!(file, "    \"{}\"", json_escape(note))?;
        if idx + 1 != notes.len()
        {
            writeln!(file, ",")?;
        }
        else
        {
            writeln!(file)?;
        }
    }
    return Ok(());
}

/// The notes a fresh analysis produces, sorted and deduplicated: context
/// hints, risks and readme insights.
fn mod_config_notes(report: &PackageReport) -> Vec<String>
{
    let mut notes = Vec::new();
    let context_hints = report.context_hints.iter().cloned();
    notes.extend(context_hints);
    let risks = report.risks.iter().cloned();
    notes.extend(risks);
    let readme_insights = report.readme_insights.iter().map(|insight| {
        format!(
            "readme {} {:.0}% [{}] {} ({}:{}): {} | evidence: {}",
            insight.kind,
            insight.confidence * PERCENT,
            insight.rule_id,
            insight.title,
            insight.source_readme,
            insight.line_number,
            insight.detail,
            insight.evidence
        )
    });
    notes.extend(readme_insights);
    notes.sort();
    notes.dedup();
    return notes;
}

pub(crate) fn update_mod_config_install_root(
    config_path: &Path,
    root_index: usize,
    root: &ModInstallRootJson,
) -> Result<(), AppError>
{
    let text = read_capped(config_path, MAX_CONTROL_FILE_BYTES)?;
    let mut json: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid mod json {}: {err}", config_path.display()))
    })?;
    let roots = json
        .get_mut("install_roots")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod json missing install_roots array: {}",
                config_path.display()
            ))
        })?;
    if root_index >= roots.len()
    {
        return Err(AppError::Usage(format!(
            "install root index {root_index} out of range for {}",
            config_path.display()
        )));
    }
    roots[root_index] = serde_json::to_value(root)
        .map_err(|err| AppError::Tool(format!("failed to serialize install root: {err}")))?;
    let formatted = serde_json::to_string_pretty(&json)
        .map_err(|err| AppError::Tool(format!("failed to write mod json: {err}")))?;
    if let Some(game_root) = state_game_root(config_path)
    {
        before_game_state_write(game_root, "mod-config-root", StateWriteKind::Routine)?;
    }
    write_text_atomic(config_path, &format!("{formatted}\n"))?;
    return Ok(());
}

fn state_game_root(config_path: &Path) -> Option<&Path>
{
    return config_path
        .ancestors()
        .find(|ancestor| {
            ancestor
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|name| name == ".sa-mod-manager")
        })
        .and_then(Path::parent);
}

/// Append an install root to an existing mod config, preserving every other
/// field. Returns `false` without writing when a root with the same
/// source/target/kind is already present, so accepting the same readme proposal
/// twice is a harmless no-op rather than a duplicate.
pub(crate) fn append_mod_config_install_root(
    config_path: &Path,
    root: &ModInstallRootJson,
) -> Result<bool, AppError>
{
    let text = read_capped(config_path, MAX_CONTROL_FILE_BYTES)?;
    let mut json: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid mod json {}: {err}", config_path.display()))
    })?;
    let roots = json
        .get_mut("install_roots")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod json missing install_roots array: {}",
                config_path.display()
            ))
        })?;
    if roots
        .iter()
        .any(|existing| is_install_root_match(existing, root))
    {
        return Ok(false);
    }
    let value = serde_json::to_value(root)
        .map_err(|err| AppError::Tool(format!("failed to serialize install root: {err}")))?;
    roots.push(value);
    let formatted = serde_json::to_string_pretty(&json)
        .map_err(|err| AppError::Tool(format!("failed to write mod json: {err}")))?;
    if let Some(game_root) = state_game_root(config_path)
    {
        before_game_state_write(game_root, "mod-config-root", StateWriteKind::Routine)?;
    }
    write_text_atomic(config_path, &format!("{formatted}\n"))?;
    return Ok(true);
}

fn is_install_root_match(existing: &serde_json::Value, root: &ModInstallRootJson) -> bool
{
    let field = |key: &str| existing.get(key).and_then(serde_json::Value::as_str);
    return field("source") == Some(root.source.as_str())
        && field("target") == Some(root.target.as_str())
        && field("kind") == Some(root.kind.as_str());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the mod config under judgment is what these name.
    const SAMPLE_ROOT_COUNT: usize = 2;
    const SAMPLE_CONFIDENCE: f32 = 0.8;
    const SAMPLE_ENTRY_COUNT: usize = 2;
    const SAMPLE_FIRST_LINE: usize = 7;
    const SAMPLE_SECOND_LINE: usize = 9;
    const SAMPLE_THIRD_LINE: usize = 11;
    const SAMPLE_CONFLICT_LINE: usize = 2;
    use crate::workspace::package_repair::{
        repair_lossy_path, repair_mod_config_package,
    };

    #[test]
    fn reimport_preserves_user_fields_and_root_edits()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "approved",
            "enabled": false,
            "custom_field": "keep me",
            "install_roots": [{
                "source": "files/CLEO",
                "target": "CLEO_custom",
                "kind": "cleo",
                "enabled": false,
                "optional": true
            }]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "auto",
            "enabled": true,
            "install_roots": [{
                "source": "files/CLEO",
                "target": "CLEO",
                "kind": "cleo",
                "enabled": true,
                "optional": false
            }],
            "notes": ["fresh analysis"]
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(merged.get("review").and_then(serde_json::Value::as_str), Some("approved"));
        assert_eq!(merged.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
        assert_eq!(
            merged.get("custom_field").and_then(serde_json::Value::as_str),
            Some("keep me")
        );
        let root = &merged["install_roots"][0];
        assert_eq!(root.get("target").and_then(serde_json::Value::as_str), Some("CLEO_custom"));
        assert_eq!(root.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
        assert!(!notes.is_empty(), "preserved changes are reported");
    }

    #[test]
    fn legacy_analysis_notes_are_replaced_on_reimport()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": [
                "readme dependency 82% [readme.requires] requires (readme.txt:5): dependency requirement: unknown target",
                "keep this hand note"
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["readme dry-run 97% [dry-run.readme-copy] install preview (readme.txt:5): will auto-propose: a -> b"]
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes: Vec<&str> = merged["notes"]
            .as_array()
            .expect("notes")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert!(
            notes.iter().any(|note| note.contains("will auto-propose")),
            "the fresh analysis note is kept: {notes:?}"
        );
        assert!(
            !notes.iter().any(|note| note.contains("stale") || note.contains("unknown target")),
            "a legacy analysis note is dropped: {notes:?}"
        );
        assert!(
            notes.contains(&"keep this hand note"),
            "a hand-written note survives: {notes:?}"
        );
    }

    #[test]
    fn reimport_refreshes_planner_owned_roots_but_keeps_hand_edits()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo",
                 "enabled": true, "optional": false},
                {"source": "models", "target": "models/custom", "kind": "direct_managed",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ]
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(
            merged["install_roots"][0]["target"],
            serde_json::json!("CLEO/cleo_plugins"),
            "a planner-owned root adopts the corrected routing"
        );
        assert_eq!(
            merged["install_roots"][1]["target"],
            serde_json::json!("models/custom"),
            "a hand-edited root stays where the user put it"
        );
        assert!(
            notes.iter().any(|note| note.contains("refreshed by the planner")),
            "the refresh is reported"
        );
    }

    #[test]
    fn reimport_adopts_new_detected_options_and_keeps_manual_ones()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["MyHandPickedOption"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["720p", "1080p"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let options = merged["available_options"].as_array().expect("options array");
        assert!(options.contains(&serde_json::json!("720p")));
        assert!(options.contains(&serde_json::json!("MyHandPickedOption")));
    }

    #[test]
    fn reimport_replaces_planner_options_but_keeps_hand_edits()
    {
        // The old options still match the planner snapshot, so the fresh
        // detection replaces them and the stale value is dropped.
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["Old tier"],
            "generated_options": ["Old tier"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["New tier"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        assert_eq!(
            merged["available_options"],
            serde_json::json!(["New tier"])
        );

        // A hand-added option is not in the snapshot, so it is kept.
        let edited = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["Old tier", "My pick"],
            "generated_options": ["Old tier"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["New tier"],
            "install_roots": []
        });
        let merged = merge_mod_config(&edited, generated, RootRefresh::Keep).value;
        let options = merged["available_options"].as_array().expect("options array");
        assert!(options.contains(&serde_json::json!("New tier")));
        assert!(options.contains(&serde_json::json!("My pick")));
    }

    #[test]
    fn legacy_notes_without_a_snapshot_are_unioned()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["my hand-written note"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["readme insight from analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes = merged["notes"].as_array().expect("notes array");
        assert!(notes.contains(&serde_json::json!("readme insight from analysis")));
        assert!(notes.contains(&serde_json::json!("my hand-written note")));
    }

    #[test]
    fn reimport_drops_stale_analysis_notes_and_keeps_hand_notes()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis", "stale analysis", "my hand-written note"],
            "generated_notes": ["fresh analysis", "stale analysis"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes = merged["notes"].as_array().expect("notes array");
        assert!(notes.contains(&serde_json::json!("fresh analysis")));
        assert!(notes.contains(&serde_json::json!("my hand-written note")));
        assert!(
            !notes.contains(&serde_json::json!("stale analysis")),
            "a note the last snapshot produced is replaced by the fresh analysis"
        );
    }

    #[test]
    fn refresh_roots_adopts_fresh_notes_outright()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["analysis", "hand-written"],
            "generated_notes": ["analysis"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Refresh).value;
        assert_eq!(merged["notes"], serde_json::json!(["fresh analysis"]));
    }

    #[test]
    fn review_resets_when_shape_changes()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "approved",
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "direct-game-tree",
            "review": "needs-review",
            "install_roots": []
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(
            merged.get("review").and_then(serde_json::Value::as_str),
            Some("needs-review")
        );
        assert!(notes.iter().any(|note| note.contains("shape changed")));
    }

    #[test]
    fn set_review_updates_only_review_and_preserves_fields()
    {
        let root = test_root("set_review_preserves");
        let config_path = state_directory(&root)
            .join("mods")
            .join("review_mod")
            .join("mod.json");
        fs::create_dir_all(config_path.parent().expect("config has a parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"review_mod","shape":"direct-game-tree","review":"needs-review","install_roots":[],"notes":["keep me"]}"#,
        )
        .expect("the test fixture is created before this assertion reads it");

        set_mod_config_review(&root, "review_mod", "approved")
            .expect("the test fixture is created before this assertion reads it");
        let value: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&config_path)
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        assert_eq!(value.get("review").and_then(serde_json::Value::as_str), Some("approved"));
        assert_eq!(
            value.get("shape").and_then(serde_json::Value::as_str),
            Some("direct-game-tree")
        );
        assert_eq!(value.get("notes").and_then(serde_json::Value::as_array).map(Vec::len), Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn update_mod_config_install_root_preserves_config_and_writes_optional()
    {
        let root = test_root("update_mod_config_root");
        let config_path = root.join("mod.json");
        fs::write(
            &config_path,
            r#"{
  "version": 1,
  "id": "test_mod",
  "package": "package.wrap",
  "enabled": true,
  "install_roots": [
    {
      "source": "old",
      "target": "modloader/old",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "notes": ["keep me"]
}
"#,
        )
        .expect("the test fixture is created before this assertion reads it");
        let updated = ModInstallRootJson {
            source: "files/CLEO".to_string(),
            target: "CLEO".to_string(),
            kind: "cleo".to_string(),
            enabled: false,
            optional: true,
        };

        update_mod_config_install_root(&config_path, 0, &updated)
            .expect("the test fixture is created before this assertion reads it");

        let parsed = read_mod_config_json(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(parsed.install_roots[0].source, "files/CLEO");
        assert_eq!(parsed.install_roots[0].target, "CLEO");
        assert_eq!(parsed.install_roots[0].kind, "cleo");
        assert!(!parsed.install_roots[0].enabled);
        assert!(parsed.install_roots[0].optional);
        let text = fs::read_to_string(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(text.contains("keep me"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn append_install_root_adds_once_and_dedups()
    {
        let root = test_root("append_mod_config_root");
        let config_path = root.join("mod.json");
        fs::write(
            &config_path,
            r#"{
  "version": 1,
  "id": "test_mod",
  "package": "package.wrap",
  "enabled": true,
  "install_roots": [
    {
      "source": "old",
      "target": "modloader/old",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "notes": ["keep me"]
}
"#,
        )
        .expect("the test fixture is created before this assertion reads it");
        let added = ModInstallRootJson {
            source: "files/CLEO".to_string(),
            target: "CLEO".to_string(),
            kind: "cleo".to_string(),
            enabled: true,
            optional: false,
        };

        // First append writes and reports it added.
        assert!(
            append_mod_config_install_root(&config_path, &added)
                .expect("the test fixture is created before this assertion reads it")
        );
        let parsed = read_mod_config_json(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(parsed.install_roots.len(), SAMPLE_ROOT_COUNT);
        assert_eq!(parsed.install_roots[1].source, "files/CLEO");
        // Other fields and the original root survive.
        assert_eq!(parsed.install_roots[0].source, "old");
        assert!(
            fs::read_to_string(&config_path)
                .expect("the test fixture is created before this assertion reads it")
                .contains("keep me")
        );

        // Re-appending the same source/target/kind is a no-op.
        assert!(
            !append_mod_config_install_root(&config_path, &added)
                .expect("the test fixture is created before this assertion reads it")
        );
        let reparsed = read_mod_config_json(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(reparsed.install_roots.len(), SAMPLE_ROOT_COUNT);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }

    #[test]
    fn readme_load_after_instructions_become_order_entries()
    {
        let instruction = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_FIRST_LINE,
            action: ReadmeAction::LoadAfter,
            source: None,
            target: Some("Proper Fixes".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Load after Proper Fixes.".to_string(),
            normalized_text: "load after proper fixes.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let required = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_SECOND_LINE,
            action: ReadmeAction::Requires,
            source: None,
            target: Some("CLEO".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Requires CLEO.".to_string(),
            normalized_text: "requires cleo.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let before = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_THIRD_LINE,
            action: ReadmeAction::LoadBefore,
            source: None,
            target: Some("Overlay Loader".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Load before Overlay Loader.".to_string(),
            normalized_text: "load before overlay loader.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let entries = readme_order_entries(&[instruction, required, before]);
        assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(entries[0].kind, "after");
        assert_eq!(entries[0].target, "Proper Fixes");
        assert!(entries[0].evidence.contains("line 7"));
        assert_eq!(entries[1].kind, "before");
        assert_eq!(entries[1].target, "Overlay Loader");
        assert!(entries[1].evidence.contains("line 11"));
    }

    #[test]
    fn readme_conflict_instructions_become_entries()
    {
        let conflict = |text: &str, line: usize| ReadmeInstruction {
            source_readme: "Incompatible Mods.txt".to_string(),
            line_number: line,
            action: ReadmeAction::Conflict,
            source: None,
            target: None,
            confidence: SAMPLE_CONFIDENCE,
            text: text.to_string(),
            normalized_text: text.to_ascii_lowercase(),
            confidence_reasons: Vec::new(),
        };
        let entries = readme_conflict_entries(&[
            conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
            conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
            conflict("These mods are not compatible", 1),
        ]);
        assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(entries[0].text, "-DXVK, DxWrapper");
        assert!(entries[0].evidence.contains("line 2"));
        assert_eq!(entries[1].text, "These mods are not compatible");
    }

    #[test]
    fn a_stored_selection_is_reused_only_when_the_caller_names_none()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-stored-includes-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let package = PathBuf::from("C:/pkg.zip");
        let dir = state_directory(&root).join("mods").join(package_id(&package));
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"pkg","package":"C:/pkg.zip","included_options":["en"]}"#,
        )
        .expect("write fixture");
        let mut includes = BTreeSet::new();
        apply_stored_includes(&mut includes, &root, &package_id(&package));
        assert_eq!(includes, BTreeSet::from(["en".to_string()]));
        let mut chosen = BTreeSet::from(["Optionals/HD".to_string()]);
        apply_stored_includes(&mut chosen, &root, &package_id(&package));
        assert_eq!(chosen, BTreeSet::from(["Optionals/HD".to_string()]));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_double_encoded_path_is_recovered_when_the_real_file_exists()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-lossy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let real = root.join("Anima\u{00e7}\u{00e3}o de Ferimento.rar");
        fs::write(&real, b"archive").expect("write fixture");
        let cedilla = real.display()
            .to_string()
            .replace('\u{00e7}', "\u{00c3}\u{00a7}");
        let repaired = cedilla.replace('\u{00e3}', "\u{00c3}\u{00a3}");
        let mojibake = PathBuf::from(repaired);
        assert!(!mojibake.exists());
        assert_eq!(repair_lossy_path(&mojibake), Some(real.clone()));
        assert_eq!(
            repair_lossy_path(&real),
            None,
            "a correct path is never rewritten"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn repairing_a_mod_config_updates_only_the_package_path()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-lossy-config-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config_dir = state.join("mods").join("moved");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let real = root.join("Anima\u{00e7}\u{00e3}o.7z");
        fs::write(&real, b"archive").expect("write fixture");
        let mojibake = real
            .display()
            .to_string()
            .replace('\u{00e7}', "\u{00c3}\u{00a7}")
            .replace('\u{00e3}', "\u{00c3}\u{00a3}");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "id": "moved",
                "package": mojibake,
                "enabled": true,
                "hand_note": "keep me",
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            }))
            .expect("serialize config"),
        )
        .expect("write config");
        let repaired = repair_mod_config_package(&root, "moved").expect("repair");
        assert_eq!(repaired, real);
        let written: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&config_path).expect("read config"),
        )
        .expect("parse config");
        assert_eq!(written["package"], real.display().to_string());
        assert_eq!(written["hand_note"], "keep me");
        assert_eq!(written["install_roots"][0]["target"], "CLEO");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
