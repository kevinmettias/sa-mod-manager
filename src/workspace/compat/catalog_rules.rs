//! Evaluates the compatibility catalog's rules against a profile's enabled mods and applies the fixes they carry.

use super::{Serialize, Path, BTreeSet, has_profile_file_ignore, state_directory, collect_files_recursive, OsStr, AppError, read_profile_json, read_modloader_overrides, write_modloader_overrides, write_profile_json_file, fs, unix_now, Write, discover_install_at, profile_ids};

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
    pub(crate) kind: String,
    pub(crate) file: Option<String>,
    pub(crate) above: Option<String>,
    pub(crate) below: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFinding
{
    pub(crate) rule: String,
    pub(crate) kind: String,
    pub(crate) severity: String,
    pub(crate) message: String,
    pub(crate) evidence: Vec<String>,
    pub(crate) fix: Option<CompatFix>,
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
    let install = discover_install_at(game_root);
    let ids = profile_ids(game_root, profile_name)?;
    let mut findings = Vec::new();
    for rule in rules
    {
        if !crate::game::is_compat_rule_applicable(install.as_ref(), rule.adapter.as_deref())
            || !is_rule_match(&rule, &ids)
        {
            continue;
        }
        match rule.kind.as_str()
        {
            "conflict" => {
                let rule_evidence_value_2 = rule_evidence(&rule, &ids);
                let rule_finding_value_5 = rule_finding(&rule, rule_evidence_value_2);
                findings.push(rule_finding_value_5);
            }
            "warning" => {
                let rule_evidence_value = rule_evidence(&rule, &ids);
                let rule_finding_value_4 = rule_finding(&rule, rule_evidence_value);
                findings.push(rule_finding_value_4);
            }
            "ignore_file" =>
            {
                if let Some(finding) =
                    ignore_file_finding(game_root, profile_name, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            "requires" =>
            {
                if let Some(finding) = requires_finding(game_root, &rule, &ids)
                {
                    findings.push(finding);
                }
            }
            "priority_above" => {
                if let Some(evidence) = priority_order_evidence(&rule, game_root, profile_name)
                {
                    let rule_finding_value = rule_finding(&rule, evidence);
                    findings.push(rule_finding_value);
                }
            }
            _ => {}
        }
    }
    return Ok(findings);
}
