//! Turns a parsed line into a scored instruction: drafts, confidence scores and review-only offers.

use super::{ReadmeDocument, InstallRootWords, ReadmeAction, ReadmeInstruction, has_install_folder_name, has_script_folder_mention, has_loader_mention};

pub(in crate::planning::analysis) const COPY_SCORE_BASE: f32 = 0.35;

pub(in crate::planning::analysis) const COPY_SCORE_VERB_BONUS: f32 = 0.25;

pub(in crate::planning::analysis) const COPY_SCORE_TARGET_BONUS: f32 = 0.25;

pub(in crate::planning::analysis) const COPY_SCORE_SOURCE_BONUS: f32 = 0.12;

pub(in crate::planning::analysis) const COPY_SCORE_CONTENT_BONUS: f32 = 0.06;

pub(in crate::planning::analysis) const COPY_SCORE_CONTEXT_BONUS: f32 = 0.06;

pub(in crate::planning::analysis) const COPY_SCORE_AMBIGUITY_PENALTY: f32 = 0.05;

pub(in crate::planning::analysis) const COPY_SCORE_MAX: f32 = 0.97;

pub(in crate::planning::analysis) struct ConfidenceScore
{
    pub(in crate::planning::analysis) value: f32,
    pub(in crate::planning::analysis) reasons: Vec<String>,
}

pub(in crate::planning::analysis) struct ReadmeInstructionContext<'a>
{
    pub(in crate::planning::analysis) document: &'a ReadmeDocument,
    pub(in crate::planning::analysis) line_number: usize,
    pub(in crate::planning::analysis) text: &'a str,
    pub(in crate::planning::analysis) normalized_text: &'a str,
}

pub(in crate::planning::analysis) struct ReadmeInstructionDraft
{
    pub(in crate::planning::analysis) action: ReadmeAction,
    pub(in crate::planning::analysis) source: Option<String>,
    pub(in crate::planning::analysis) target: Option<String>,
    pub(in crate::planning::analysis) confidence: ConfidenceScore,
}

pub(in crate::planning::analysis) struct CopyInstructionScoreInput<'a>
{
    pub(in crate::planning::analysis) source: &'a Option<String>,
    pub(in crate::planning::analysis) target: &'a Option<String>,
    pub(in crate::planning::analysis) line: &'a str,
    pub(in crate::planning::analysis) install_verb: bool,
    pub(in crate::planning::analysis) install_section: bool,
    pub(in crate::planning::analysis) root_words: &'a InstallRootWords,
}

/// An instruction kept for human review: it names something the parser cannot
/// place safely, so no source or destination is claimed.
pub(in crate::planning::analysis) fn review_only_instruction(
    context: &ReadmeInstructionContext<'_>,
    reason: String,
) -> ReadmeInstruction
{
    return readme_instruction(
        context,
        ReadmeInstructionDraft {
            action: ReadmeAction::Copy,
            source: None,
            target: None,
            confidence: ConfidenceScore {
                value: crate::settings::readme_review_confidence(),
                reasons: vec![reason],
            },
        },
    );
}

pub(in crate::planning::analysis) fn readme_instruction(
    context: &ReadmeInstructionContext<'_>,
    draft: ReadmeInstructionDraft,
) -> ReadmeInstruction
{
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: draft.action,
        source: draft.source,
        target: draft.target,
        confidence: draft.confidence.value,
        text: context.text.to_string(),
        normalized_text: context.normalized_text.to_string(),
        confidence_reasons: draft.confidence.reasons,
    };
}

pub(in crate::planning::analysis) fn copy_instruction_score(input: CopyInstructionScoreInput<'_>) -> ConfidenceScore
{
    let mut confidence: f32 = COPY_SCORE_BASE;
    let mut reasons = Vec::new();
    if input.source.is_some()
    {
        confidence += COPY_SCORE_VERB_BONUS;
        reasons.push("source matched readme/package contents".to_string());
    }
    if input.target.is_some()
    {
        confidence += COPY_SCORE_TARGET_BONUS;
        reasons.push("target resolved to a game folder".to_string());
    }
    if input.install_verb
    {
        confidence += COPY_SCORE_SOURCE_BONUS;
        reasons.push("install/copy verb present".to_string());
    }
    if input.install_section
    {
        confidence += COPY_SCORE_CONTENT_BONUS;
        reasons.push("inside install/manual section".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has_install_folder_name(input.line, input.root_words)
        || has_script_folder_mention(input.line)
        || has_loader_mention(input.line)
    {
        confidence += COPY_SCORE_CONTEXT_BONUS;
        reasons.push("target wording is explicit".to_string());
    }
    if input.line.contains("contents")
    {
        confidence -= COPY_SCORE_AMBIGUITY_PENALTY;
        reasons.push("source wording says contents; review destination shape".to_string());
    }
    if input.source.is_none()
    {
        reasons.push("source not found".to_string());
    }
    if input.target.is_none()
    {
        reasons.push("target not found".to_string());
    }
    return ConfidenceScore {
        value: confidence.clamp(0.0, COPY_SCORE_MAX),
        reasons,
    }
}
