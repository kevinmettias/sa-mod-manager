use crate::prelude::*;

/// A user-overridable compatibility rule. The bundled catalog lives in
/// `rules/sa-compat.json`; a config `compatibility_rules` file replaces rules by
/// id and can add new ones.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CompatRule
{
    pub(crate) id: String,
    /// `conflict`, `ignore_file`, `requires`, `warning`, or `priority_above`.
    pub(crate) kind: String,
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
    pub(crate) severity: String,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) evidence: Vec<String>,
    #[serde(default)]
    pub(crate) fix: Option<CompatRuleFix>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CompatRuleFix
{
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) file: Option<String>,
    #[serde(default)]
    pub(crate) above: Option<String>,
    #[serde(default)]
    pub(crate) below: Option<String>,
}

#[derive(Deserialize)]
struct RuleFile
{
    #[serde(default)]
    rules: Vec<CompatRule>,
}

const BUNDLED_RULES: &str = include_str!("../../rules/sa-compat.json");

pub(crate) fn compat_rules() -> Vec<CompatRule>
{
    return compat_rules_with(crate::settings::configured_compat_rules().as_deref());
}

fn compat_rules_with(path: Option<&Path>) -> Vec<CompatRule>
{
    let mut rules = serde_json::from_str::<RuleFile>(BUNDLED_RULES)
        .map(|file| file.rules)
        .unwrap_or_default();
    let Some(path) = path else {
        return rules;
    };
    let Ok(text) = read_capped(path, MAX_CONTROL_FILE_BYTES) else {
        log_warn!("compatibility rules `{}` could not be read", path.display());
        return rules;
    };
    let Ok(file) = serde_json::from_str::<RuleFile>(&text) else {
        log_warn!("compatibility rules `{}` is not valid JSON", path.display());
        return rules;
    };
    for rule in file.rules
    {
        if let Some(existing) = rules.iter_mut().find(|existing| existing.id == rule.id)
        {
            *existing = rule;
        }
        else
        {
            rules.push(rule);
        }
    }
    return rules;
}

pub(crate) struct PriorityConstraint
{
    pub(crate) id: String,
    pub(crate) above: String,
    pub(crate) below: String,
}

/// `priority_above` rules the planner's folder-order solver must honor. The
/// bundled catalog and any user overrides both feed this list.
pub(crate) fn priority_constraints() -> Vec<PriorityConstraint>
{
    return compat_rules()
        .into_iter()
        .filter(|rule| rule.kind == "priority_above")
        .filter_map(|rule| {
            Some(PriorityConstraint {
                id: rule.id,
                above: rule.above?,
                below: rule.below?,
            })
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn bundled_rules_parse_and_are_unique()
    {
        let rules = compat_rules_with(None);
        assert!(rules.iter().any(|rule| rule.id == "storyline-proper-fixes"));
        assert!(rules.iter().any(|rule| rule.kind == "ignore_file"));
        let mut ids: Vec<&str> = rules.iter().map(|rule| rule.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), rules.len());
    }

    #[test]
    fn user_rules_replace_by_id()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-rules-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("rules.json");
        fs::write(
            &path,
            r#"{"version":1,"rules":[{"id":"storyline-proper-fixes","kind":"warning","severity":"info","message":"downgraded","when":[]}]}"#,
        )
        .expect("write fixture");
        let rules = compat_rules_with(Some(&path));
        let rule = rules
            .iter()
            .find(|rule| rule.id == "storyline-proper-fixes")
            .expect("rule present");
        assert_eq!(rule.severity, "info");
        assert_eq!(rule.message, "downgraded");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
