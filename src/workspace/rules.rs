// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::model::Severity;
use crate::prelude::*;

/// A user-overridable compatibility rule. Bundled rules live in game packages'
/// `compatibility-rules.json`; a config `compatibility_rules` file replaces
/// rules by id and can add new ones.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CompatRule
{
    pub(crate) id: String,
    /// `conflict`, `ignore_file`, `requires`, `warning`, or `priority_above`.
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
    /// Adapter id this rule is scoped to (`gta-sa`, `gta-iv`, ...). Absent, a
    /// compatibility check treats the rule as part of the SA catalog (see
    /// `is_compat_rule_applicable`), while a `priority_above` constraint still orders
    /// folders on any game.
    #[serde(default)]
    pub(crate) adapter: Option<String>,
    // typed-selection: severity
    pub(crate) severity: Severity,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) evidence: Vec<String>,
    #[serde(default)]
    pub(crate) fix: Option<CompatRuleFix>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CompatRuleFix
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

#[derive(Deserialize)]
struct RuleFile
{
    #[serde(default)]
    rules: Vec<CompatRule>,
}

pub(crate) fn compat_rules() -> Vec<CompatRule>
{
    return compat_rules_with(crate::settings::configured_compat_rules().as_deref());
}

fn compat_rule_from_spec(
    spec: &crate::capabilities::package_store::CompatRuleSpec,
) -> CompatRule
{
    return CompatRule {
        id: spec.id.clone(),
        kind: spec.kind.clone(),
        when: spec.when.clone(),
        unless: spec.unless.clone(),
        target: spec.target.clone(),
        file: spec.file.clone(),
        requires: spec.requires.clone(),
        above: spec.above.clone(),
        below: spec.below.clone(),
        adapter: spec.adapter.clone(),
        severity: spec.severity,
        message: spec.message.clone(),
        evidence: spec.evidence.clone(),
        fix: spec.fix.as_ref().map(|fix| CompatRuleFix {
            kind: fix.kind.clone(),
            file: fix.file.clone(),
            above: fix.above.clone(),
            below: fix.below.clone(),
        }),
    };
}

fn package_compat_rules() -> Vec<CompatRule>
{
    let Ok(roots) = crate::capabilities::platform_package_roots() else
    {
        return Vec::new();
    };
    let Ok(packages) = crate::capabilities::load_packages(&roots) else
    {
        return Vec::new();
    };
    let mut rules: Vec<CompatRule> = Vec::new();
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(_) = &record.outcome else
        {
            continue;
        };
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        let Some(spec) = resolved.compatibility.as_ref() else
        {
            continue;
        };
        for rule in &spec.compatibility_rules
        {
            if rules.iter().any(|existing| existing.id == rule.id)
            {
                continue;
            }
            rules.push(compat_rule_from_spec(rule));
        }
    }
    return rules;
}

fn compat_rules_with(path: Option<&Path>) -> Vec<CompatRule>
{
    let mut rules = package_compat_rules();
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
    let mut seen_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for rule in &file.rules
    {
        let id = rule.id.trim().to_string();
        if !seen_ids.insert(id.clone())
        {
            log_warn!(
                "compatibility rules `{}` declares `{id}` more than once; ignoring the file",
                path.display()
            );
            return rules;
        }
    }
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
    pub(crate) adapter: Option<String>,
}

impl PriorityConstraint
{
    /// A rule with no adapter scope applies to any detected game; a scoped
    /// rule applies only to that adapter. This lets the bundled SA catalog
    /// stay SA-only while a user catalog can order GTA IV/V or Saints Row.
    pub(crate) fn is_applicable_to(&self, adapter_key: &str) -> bool
    {
        return self
            .adapter
            .as_deref()
            .is_none_or(|scope| scope.eq_ignore_ascii_case(adapter_key));
    }
}

/// `priority_above` rules the planner's folder-order solver must honor. The
/// bundled catalog and any user overrides both feed this list.
pub(crate) fn priority_constraints() -> Vec<PriorityConstraint>
{
    return compat_rules()
        .into_iter()
        .filter(|rule| rule.kind == CompatRuleKind::PriorityAbove)
        .filter_map(|rule| {
            Some(PriorityConstraint {
                id: rule.id,
                above: rule.above?,
                below: rule.below?,
                adapter: rule.adapter,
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
        assert!(rules.iter().any(|rule| rule.kind == CompatRuleKind::IgnoreFile));
        assert!(
            rules
                .iter()
                .any(|rule| rule.id == "proper-fixes-standard-and-rosa-variant")
        );
        let priority = rules
            .iter()
            .find(|rule| rule.id == "priority-proper-fixes-above-rosa")
            .fixture("bundled priority rule");
        assert_eq!(
            priority.adapter.as_deref(),
            Some("gta-sa"),
            "the bundled catalog is scoped to San Andreas"
        );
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
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("rules.json");
        fs::write(
            &path,
            r#"{"version":1,"rules":[{"id":"storyline-proper-fixes","kind":"warning","severity":"info","message":"downgraded","when":[]}]}"#,
        )
        .fixture("write fixture");
        let rules = compat_rules_with(Some(&path));
        let rule = rules
            .iter()
            .find(|rule| rule.id == "storyline-proper-fixes")
            .fixture("rule present");
        assert_eq!(rule.severity, Severity::Info);
        assert_eq!(rule.message, "downgraded");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_catalog_rule_can_be_scoped_to_one_adapter()
    {
        let path = std::env::temp_dir().join(format!(
            "sa-mod-manager-catalog-scope-{}-{}",
            std::process::id(),
            unix_now()
        ));
        std::fs::write(
            &path,
            r#"{"rules":[
                {"id":"iv-priority","kind":"priority_above","adapter":"gta-iv","above":"a","below":"b","severity":"error","message":"m"},
                {"id":"generic-priority","kind":"priority_above","above":"x","below":"y","severity":"error","message":"m"}
            ]}"#,
        )
        .fixture("write catalog");
        let rules = compat_rules_with(Some(&path));
        let scoped = rules
            .iter()
            .find(|rule| rule.id == "iv-priority")
            .fixture("scoped rule");
        assert_eq!(scoped.adapter.as_deref(), Some("gta-iv"));
        let generic = rules
            .iter()
            .find(|rule| rule.id == "generic-priority")
            .fixture("generic rule");
        assert!(generic.adapter.is_none());

        let scoped = PriorityConstraint {
            id: "iv-priority".to_string(),
            above: "a".to_string(),
            below: "b".to_string(),
            adapter: Some("gta-iv".to_string()),
        };
        assert!(scoped.is_applicable_to("gta-iv"));
        assert!(!scoped.is_applicable_to("gta-sa"));
        let generic = PriorityConstraint {
            adapter: None,
            ..scoped
        };
        assert!(generic.is_applicable_to("saints-row-2"));
        std::fs::remove_file(&path).fixture("remove catalog");
    }

    #[test]
    fn user_rules_with_duplicate_ids_are_ignored()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-rules-duplicate-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("rules.json");
        fs::write(
            &path,
            r#"{"version":1,"rules":[{"id":"duplicate","kind":"warning","severity":"info","message":"one","when":[]},{"id":"duplicate","kind":"warning","severity":"info","message":"two","when":[]}]}"#,
        )
        .fixture("write fixture");
        let rules = compat_rules_with(Some(&path));
        assert!(rules.iter().all(|rule| return rule.id != "duplicate"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
