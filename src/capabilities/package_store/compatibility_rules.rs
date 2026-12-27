//! `compatibility-rules.json`: known problems between mods, and their fixes.

use crate::model::Severity;
use crate::prelude::*;

/// A semantic compatibility rule a package declares in
/// `compatibility-rules.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CompatRuleSpec
{
    pub(crate) id: String,
    // typed-selection: kind
    pub(crate) kind: CompatRuleKind,
    #[serde(default)]
    pub(crate) when: Vec<String>,
    #[serde(default)]
    pub(crate) unless: Vec<String>,
    #[serde(default)]
    pub(crate) target: Vec<String>,
    #[serde(default)]
    pub(crate) file: Option<String>,
    #[serde(default)]
    pub(crate) requires: Option<String>,
    #[serde(default)]
    pub(crate) above: Option<String>,
    #[serde(default)]
    pub(crate) below: Option<String>,
    #[serde(default)]
    pub(crate) adapter: Option<String>,
    // typed-selection: severity
    pub(crate) severity: Severity,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) evidence: Vec<String>,
    #[serde(default)]
    pub(crate) fix: Option<CompatRuleFixSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CompatRuleFixSpec
{
    // typed-selection: kind
    pub(crate) kind: CompatRuleFixKind,
    #[serde(default)]
    pub(crate) file: Option<String>,
    #[serde(default)]
    pub(crate) above: Option<String>,
    #[serde(default)]
    pub(crate) below: Option<String>,
}

/// Loader vocabulary a package declares in `readme.toml`: how its readmes name
/// the loader, rule it out, or name an install without it.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct RuntimeStepSpec
{
    pub(crate) label: String,
    pub(crate) names: Vec<String>,
    pub(crate) files: Vec<String>,
}

pub(super) fn parse_compatibility_rules_file(path: &Path) -> Result<Vec<CompatRuleSpec>, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: CompatibilityRulesFile = serde_json::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    if let Some(version) = parsed.version.filter(|version| return *version != RULES_VERSION)
    {
        return Err(format!(
            "{} has version {version}; the program reads version {RULES_VERSION}",
            path.display()
        ));
    }
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for rule in &parsed.rules
    {
        if rule.id.trim().is_empty()
        {
            return Err(format!("{} has a compatibility rule with an empty id", path.display()));
        }
        if !seen.insert(rule.id.clone())
        {
            return Err(format!("{} declares compatibility rule `{}` twice", path.display(), rule.id));
        }
        if rule.message.trim().is_empty()
        {
            return Err(format!(
                "{} compatibility rule `{}` needs a message",
                path.display(),
                rule.id
            ));
        }
    }
    return Ok(parsed.rules);
}

/// The one layout of the file there has been so far.
const RULES_VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompatibilityRulesFile
{
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    rules: Vec<CompatRuleSpec>,
}
