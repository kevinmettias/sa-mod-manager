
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
    let mut value = crate::parsing::read_mod_config_value(&path)?;
    if review == "approved"
    {
        refuse_approval_that_installs_nothing(&value, mod_id)?;
    }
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

/// An approval says the mod is ready to run. A mod with no enabled install
/// root installs nothing, so approving it hides that every profile enabling it
/// gets nothing at all (its payload is all manual steps, or no rule placed
/// it). Its pending steps must be resolved, or a root given, first.
fn refuse_approval_that_installs_nothing(
    config: &serde_json::Value,
    mod_id: &str,
) -> Result<(), AppError>
{
    let enabled_roots = config
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter(|root| {
                    root.get("enabled")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(true)
                })
                .count()
        })
        .unwrap_or(0);
    if enabled_roots > 0
    {
        return Ok(());
    }
    let manual_steps = config
        .get("manual_payloads")
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    return Err(AppError::Usage(format!(
        "cannot approve `{mod_id}`: it has no enabled install root, so it would install nothing \
         ({manual_steps} manual step(s) pending). `mod info {mod_id}` shows its roots and steps; \
         resolve them or give it an install root before approving."
    )));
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
    let adapter = discover_install_at(&plan.game_root).map_or(GameAdapterId::GtaSa, |install| install.adapter);
    return report
        .manual_payloads
        .iter()
        .filter(|payload| !is_payload_planned(payload, plan, adapter))
        .collect();
}

fn is_payload_planned(payload: &ManualPayload, plan: &InstallPlan, adapter: GameAdapterId) -> bool
{
    // Save data is never materialized by an operation (copy-time guard), so it
    // stays a manual step even when a readme root names the folder.
    if payload.tool == "game saves"
    {
        return false;
    }
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    // A copy never applies these, so a planned folder holding one still
    // leaves the step to do: an OpenIV package is installed through OpenIV
    // (the game never reads it loose), and a game executable is a protected
    // file no run copies.
    if path.ends_with(".oiv") || payload.tool == "game executable"
    {
        return false;
    }
    // A copied GTA V add-on pack still has to be listed in dlclist.xml.
    if adapter.needs_pack_listing(&plan.game_root, &path)
    {
        return false;
    }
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
