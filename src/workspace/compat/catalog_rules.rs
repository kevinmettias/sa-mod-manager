//! Evaluates the compatibility catalog's rules against a profile's enabled mods and applies the fixes they carry.

use super::{Serialize, Path, BTreeSet, has_profile_file_ignore, state_directory, collect_files_recursive, OsStr, AppError, read_profile_json, read_modloader_overrides, write_modloader_overrides, write_profile_json_file, fs, unix_now, Write, profile_ids};
use crate::model::{CompatRuleFixKind, CompatRuleKind, Severity};

mod findings;
mod id_matching;
mod fixes;

pub(super) use self::findings::ignore_file_finding;
pub(super) use self::findings::requires_finding;
pub(super) use self::findings::priority_order_evidence;
pub(super) use self::findings::folders_named_by;
pub(super) use self::findings::rule_evidence;
pub(super) use self::findings::rule_finding;
pub(super) use self::id_matching::is_rule_match;
pub(crate) use self::id_matching::is_id_match;
pub(crate) use self::fixes::apply_compat_fixes;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFix
{
    pub(crate) kind: CompatRuleFixKind,
    pub(crate) file: Option<String>,
    pub(crate) above: Option<String>,
    pub(crate) below: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFinding
{
    pub(crate) rule: String,
    pub(crate) kind: CompatRuleKind,
    pub(crate) severity: Severity,
    pub(crate) message: String,
    pub(crate) evidence: Vec<String>,
    pub(crate) fix: Option<CompatFix>,
}

/// Whether the catalog holds a rule about the game at `game_root`.
pub(crate) fn has_compat_rules(game_root: &Path) -> bool
{
    let context = crate::game::GameContext::resolve(game_root);
    return super::super::rules::compat_rules()
        .iter()
        .any(|rule| return crate::game::is_compat_rule_applicable(&context, rule.adapter.as_deref()));
}

/// Semantic checks driven by the bundled/user compatibility catalog.
/// A rule's `when` tokens all have to match enabled ids; `unless` tokens must not.
pub(crate) fn check_profile_compat(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<CompatFinding>, AppError>
{
    return check_profile_compat_with(game_root, profile_name, super::super::rules::compat_rules());
}

pub(super) fn check_profile_compat_with(
    game_root: &Path,
    profile_name: &str,
    rules: Vec<super::super::rules::CompatRule>,
) -> Result<Vec<CompatFinding>, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let ids = profile_ids(game_root, profile_name)?;
    let mut findings = Vec::new();
    for rule in rules
    {
        if !crate::game::is_compat_rule_applicable(&context, rule.adapter.as_deref())
            || !is_rule_match(&rule, &ids)
        {
            continue;
        }
        match rule.kind
        {
            CompatRuleKind::Conflict => {
                let rule_evidence_value_2 = rule_evidence(&rule, &ids);
                let rule_finding_value_5 = rule_finding(&rule, rule_evidence_value_2);
                findings.push(rule_finding_value_5);
            }
            CompatRuleKind::Warning => {
                let rule_evidence_value = rule_evidence(&rule, &ids);
                let rule_finding_value_4 = rule_finding(&rule, rule_evidence_value);
                findings.push(rule_finding_value_4);
            }
            CompatRuleKind::IgnoreFile =>
            {
                if let Some(finding) =
                    ignore_file_finding(game_root, profile_name, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            CompatRuleKind::Requires =>
            {
                if let Some(finding) = requires_finding(game_root, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            CompatRuleKind::PriorityAbove => {
                if let Some(evidence) = priority_order_evidence(&rule, game_root, profile_name)
                {
                    let rule_finding_value = rule_finding(&rule, evidence);
                    findings.push(rule_finding_value);
                }
            }
        }
    }
    return Ok(findings);
}
