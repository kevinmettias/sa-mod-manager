//! The builder that fills in the boilerplate of a doctor finding.

use super::{Fact, Severity, Finding};

pub(super) struct FindingDraft
{
    pub(super) category: String,
    pub(super) id: String,
    pub(super) severity: Severity,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) evidence: Vec<String>,
    pub(super) suggested_fix: Option<String>,
    pub(super) install_from: Option<String>,
    pub(super) fact: Option<Fact>,
}

impl FindingDraft
{
    pub(super) fn detail(mut self, detail: impl Into<String>) -> Self
    {
        self.detail = detail.into();
        return self;
    }

    pub(super) fn evidence(mut self, evidence: Vec<String>) -> Self
    {
        self.evidence = evidence;
        return self;
    }

    pub(super) fn fix(mut self, fix: impl Into<String>) -> Self
    {
        self.suggested_fix = Some(fix.into());
        return self;
    }

    /// This only states how things are: nothing is wrong, and nothing is to be done.
    pub(super) fn fact(mut self, label: &str, value: impl Into<String>) -> Self
    {
        self.fact = Some(Fact::new(label, value));
        return self;
    }

    /// Installing the loader files of this mod mends it.
    pub(super) fn install_from(mut self, mod_id: Option<String>) -> Self
    {
        self.install_from = mod_id;
        return self;
    }

    pub(super) fn new(category: &str, id: &str, severity: Severity, title: &str) -> Self
    {
        return Self {
            category: category.to_string(),
            id: id.to_string(),
            severity,
            title: title.to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suggested_fix: None,
            install_from: None,
            fact: None,
        };
    }

    pub(super) fn push(self, findings: &mut Vec<Finding>)
    {
        findings.push(Finding {
            id: self.id,
            severity: self.severity,
            category: self.category,
            title: self.title,
            detail: self.detail,
            evidence: self.evidence,
            suppressed: false,
            put_aside: false,
            fact: self.fact,
            install_from: self.install_from,
            suggested_fix: self.suggested_fix,
        });
    }
}
