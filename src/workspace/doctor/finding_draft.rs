//! The builder that fills in the boilerplate of a doctor finding.

use super::{Severity, Finding};

pub(super) struct FindingDraft
{
    pub(super) category: String,
    pub(super) id: String,
    pub(super) severity: Severity,
    pub(super) title: String,
    pub(super) detail: String,
    pub(super) evidence: Vec<String>,
    pub(super) suppressed: bool,
    pub(super) suggested_fix: Option<String>,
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

    pub(super) fn suppressed(mut self, suppressed: bool) -> Self
    {
        self.suppressed = suppressed;
        return self;
    }

    pub(super) fn fix(mut self, fix: impl Into<String>) -> Self
    {
        self.suggested_fix = Some(fix.into());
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
            suppressed: false,
            suggested_fix: None,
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
            suppressed: self.suppressed,
            suggested_fix: self.suggested_fix,
        });
    }
}
