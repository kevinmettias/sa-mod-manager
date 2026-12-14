//! The mod.json text a fresh analysis and plan generate, field by field.

use super::{PackageReport, InstallPlan, Path, AppError, Write, json_escape, InstallOperation, readme_conflict_entries, readme_order_entries, normalize_path, target_template};

pub(super) const PERCENT: f32 = 100.0;

pub(super) fn write_mod_config_header(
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

pub(super) fn write_mod_config_install_roots(file: &mut Vec<u8>, plan: &InstallPlan) -> Result<(), AppError>
{
    for (idx, op) in plan.operations.iter().enumerate()
    {
        write_mod_config_install_root(file, plan, op, idx)?;
    }
    return Ok(());
}

pub(super) fn write_mod_config_install_root(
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

pub(super) fn write_mod_config_generated_roots(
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

pub(super) fn write_mod_config_manual_payloads(
    file: &mut Vec<u8>,
    report: &PackageReport,
    plan: &InstallPlan,
) -> Result<(), AppError>
{
    let payloads = super::super::manual_steps::final_manual_payloads(report, plan);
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

pub(super) fn write_mod_config_package_metadata(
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

pub(super) fn write_mod_config_options(file: &mut Vec<u8>, report: &PackageReport, plan: &InstallPlan) -> Result<(), AppError>
{
    // `generated_options` is the planner's snapshot: a re-import can replace
    // options that still match it (stale detections) while keeping hand edits,
    // exactly like `generated_roots`.
    write_json_string_array(file, "available_options", &report.option_groups)?;
    write_json_string_array(file, "generated_options", &report.option_groups)?;
    write_json_string_array(file, "included_options", &plan.included_options)?;
    return Ok(());
}

pub(super) fn write_mod_config_readme_conflicts(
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

pub(super) fn write_mod_config_readme_order(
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

pub(super) fn write_mod_config_notes(file: &mut Vec<u8>, report: &PackageReport) -> Result<(), AppError>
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
pub(super) fn mod_config_notes(report: &PackageReport) -> Vec<String>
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

/// Record the target the plan actually resolved (it is adapter-aware: GTA IV
/// routes ASI content to `plugins/`, overlays keep their folder, ...). Fall
/// back to the template only if the root is outside the game root, which
/// should not happen for a valid plan.
pub(super) fn install_root_target(plan: &InstallPlan, op: &InstallOperation) -> String
{
    return match op.target_root.strip_prefix(&plan.game_root) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => normalize_path(&relative.display().to_string()),
        Err(_) => target_template(&op.target_kind, &plan.package_id),
    };
}

pub(super) fn write_json_comma_or_newline(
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

pub(super) fn write_json_string_array(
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
