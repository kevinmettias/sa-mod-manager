//! Finding and severity types the host maps onto its doctor report.

/// How serious a doctor finding is. Suppressed findings are still present in
/// the report but do not affect the summary or exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity
{
    Info,
    Warning,
    Error,
}

/// A label with its value, as "Program" with "Game.exe".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact
{
    pub label: String,
    pub value: String,
}

/// One evidence-backed health finding.
#[derive(Clone, Debug)]
pub struct Finding
{
    pub id: String,
    pub severity: Severity,
    pub category: String,
    pub title: String,
    pub detail: String,
    pub evidence: Vec<String>,
    pub suppressed: bool,
    pub suggested_fix: Option<String>,
    /// What this only states about the game as it is. The window lists it with the
    /// other facts instead of among what is to be read.
    pub fact: Option<Fact>,
}

/// The builder that fills in the boilerplate of a doctor finding.
pub struct FindingDraft
{
    category: String,
    id: String,
    severity: Severity,
    title: String,
    detail: String,
    evidence: Vec<String>,
    suppressed: bool,
    suggested_fix: Option<String>,
    fact: Option<Fact>,
}

impl FindingDraft
{
    pub fn new(category: &str, id: &str, severity: Severity, title: &str) -> Self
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
            fact: None,
        };
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self
    {
        self.detail = detail.into();
        return self;
    }

    pub fn evidence(mut self, evidence: Vec<String>) -> Self
    {
        self.evidence = evidence;
        return self;
    }

    pub fn suppressed(mut self, suppressed: bool) -> Self
    {
        self.suppressed = suppressed;
        return self;
    }

    pub fn fix(mut self, fix: impl Into<String>) -> Self
    {
        self.suggested_fix = Some(fix.into());
        return self;
    }

    /// This only states how things are: nothing is wrong, and nothing is to be done.
    pub fn fact(mut self, label: impl Into<String>, value: impl Into<String>) -> Self
    {
        self.fact = Some(Fact { label: label.into(), value: value.into() });
        return self;
    }

    pub fn push(self, findings: &mut Vec<Finding>)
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
            fact: self.fact,
        });
    }
}
