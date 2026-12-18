//! Collects install instructions from every line of every readme document.

use super::{PackageReport, package_source_candidates, discover_install_at, install_root_aliases, ReadmeLineInputs, is_change_log_document, ReadmeAction, BTreeSet, ReadmeDocument, ReadmeInstruction, readme_line_contexts, readme_multi_folder_instructions, readme_instruction_from_line, with_other_named_files, ReadmeLineContext, GameAdapterId, is_loader_ruled_out, MATCH_CONFIDENCE_STEP};

pub(in crate::planning::analysis) const CONFIDENCE_PERCENT_SCALE: f32 = 100.0;

pub(in crate::planning::analysis) fn collect_readme_instructions(report: &mut PackageReport, context: &crate::game::GameContext)
{
    let source_candidates = package_source_candidates(report);
    let adapter = context.adapter();
    let game_root_aliases = install_root_aliases(context);
    let line_inputs = ReadmeLineInputs {
        source_candidates: &source_candidates,
        adapter,
        game_root_aliases: &game_root_aliases,
        game_context: context,
    };
    let mut instructions = Vec::new();
    for document in &report.readme_documents
    {
        // A changelog describes what once changed, not how to install this
        // package: its "fixed the CLEO copy" lines are not instructions.
        if is_change_log_document(&document.path)
        {
            continue;
        }
        for instruction in readme_document_instructions(document, &line_inputs, report)
        {
            add_readme_instruction_hint(&instruction, &mut report.context_hints);
            instructions.push(instruction);
        }
    }
    report.readme_instructions = instructions;
    report.conditional_sources = report.readme_instructions.iter()
        .filter(|instruction| instruction.action == ReadmeAction::ConditionalCopy)
        .filter_map(|instruction| instruction.source.clone()).collect::<BTreeSet<_>>()
        .into_iter().collect();
    crate::planning::conditional_options::register_conditional_options(report);
}

/// Every instruction one readme document contributes. A line naming several
/// asset folders expands into one instruction per folder; otherwise the line
/// yields at most one.
pub(in crate::planning::analysis) fn readme_document_instructions(
    document: &ReadmeDocument,
    inputs: &ReadmeLineInputs<'_>,
    report: &PackageReport,
) -> Vec<ReadmeInstruction>
{
    let mut instructions = Vec::new();
    // Lowercased in full: a Cyrillic heading ("Без ModLoader") keeps its
    // capital through ASCII-only lowercasing and misses its phrase.
    let document_lower = document.text.to_lowercase();
    for context in readme_line_contexts(&document.text)
    {
        let multi =
            readme_multi_folder_instructions(document, &context, inputs, &report.entries);
        let mut found: Vec<ReadmeInstruction> = if multi.is_empty()
        {
            readme_instruction_from_line(document, &context, inputs, report)
                .map_or_else(Vec::new, |instruction| with_other_named_files(instruction, &context, &report.entries))
        }
        else
        {
            multi
        };
        if is_loader_free_alternative(
            &context,
            &document_lower,
            inputs.game_context,
            inputs.adapter,
        )
        {
            found.iter_mut().for_each(offer_without_applying);
        }
        instructions.extend(found);
    }
    return instructions;
}

/// Whether a line belongs to the method for players without the loader (its
/// heading or paragraph says "without Mod Loader") in a readme that also
/// installs through it: the manager installs through the loader, so that
/// method is the other one, not this install's.
pub(in crate::planning::analysis) fn is_loader_free_alternative(
    context: &ReadmeLineContext,
    document_lower: &str,
    game_context: &crate::game::GameContext,
    adapter: Option<GameAdapterId>,
) -> bool
{
    let scope = format!(
        "{} {}",
        context.section.as_deref().unwrap_or_default(),
        context.paragraph
    )
    .to_lowercase();
    let names_loader_free = if let Some(spec) = game_context.readme_spec()
    {
        spec.loader_free_phrases
            .iter()
            .any(|phrase| scope.contains(phrase))
    }
    else
    {
        adapter.is_some_and(|adapter| {
            adapter
                .loader_free_phrases()
                .iter()
                .any(|phrase| scope.contains(phrase))
        })
    };
    return names_loader_free && !game_context.readme_loader_ruled_out(adapter, document_lower);
}

/// Keep a copy step as an offer below the automatic threshold, with the
/// reason it is not applied.
pub(in crate::planning::analysis) fn offer_without_applying(instruction: &mut ReadmeInstruction)
{
    if !matches!(instruction.action, ReadmeAction::Copy)
    {
        return;
    }
    let below_auto = crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP;
    instruction.confidence = instruction.confidence.min(below_auto);
    instruction
        .confidence_reasons
        .push("the readme's method for players without the loader; the loader's method installs".to_string());
}

pub(in crate::planning::analysis) fn add_readme_instruction_hint(instruction: &ReadmeInstruction, hints: &mut BTreeSet<String>)
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    hints.insert(format!(
        "readme instruction {} {} -> {} confidence {:.0}% ({}, line {}){}",
        instruction.action,
        source,
        target,
        instruction.confidence * CONFIDENCE_PERCENT_SCALE,
        instruction.source_readme,
        instruction.line_number,
        crate::planning::readme_prose::review_reason_note(
            &instruction.confidence_reasons,
            if instruction.confidence >= crate::settings::readme_auto_confidence()
            {
                crate::planning::readme_prose::ReviewNote::AutoProposed
            }
            else
            {
                crate::planning::readme_prose::ReviewNote::NeedsReview
            },
        )
    ));
}
