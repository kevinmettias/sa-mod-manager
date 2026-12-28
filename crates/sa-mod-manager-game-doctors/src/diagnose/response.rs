//! The wire form of a doctor's answer.

use crate::finding::{Finding, Severity};
use serde_json::{Value, json};

/// The longest detail or evidence line a doctor sends. The host refuses an
/// answer with a much longer text, and a quoted log line or launch command file
/// can be as long as the file itself.
const MAX_TEXT_CHARS: usize = 8 * 1024;
/// The longest title, id or category a doctor sends.
const MAX_LINE_CHARS: usize = 512;

/// What one doctor found.
pub(crate) struct Report
{
    pub(crate) findings: Vec<Finding>,
    /// The runtime profile the game has switched on, for a runtime with one.
    pub(crate) activated_profile: Option<String>,
}

impl Report
{
    pub(crate) fn of(findings: Vec<Finding>) -> Self
    {
        return Self { findings, activated_profile: None };
    }

    pub(crate) fn into_json(self) -> Value
    {
        let mut value = findings_json(self.findings);
        if let Some(object) = value.as_object_mut()
        {
            object.insert("activated_profile".to_string(), json!(self.activated_profile));
        }
        return value;
    }
}

fn severity_id(severity: Severity) -> &'static str
{
    return match severity
    {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Error => "error",
    };
}

fn bounded(text: String) -> String
{
    let Some((end, _)) = text.char_indices().nth(MAX_TEXT_CHARS) else
    {
        return text;
    };
    return format!("{}...", text.get(..end).unwrap_or_default());
}

/// A title or id as one line. Either may quote a file: the host refuses an
/// answer whose title has a control character, and one odd text key in a
/// script's file must not cost the user the whole report.
fn one_line(text: &str) -> String
{
    let line: String = text
        .chars()
        .map(|character| return if character.is_control() { ' ' } else { character })
        .take(MAX_LINE_CHARS)
        .collect();
    return line.trim().to_string();
}

/// Findings in the format every doctor operation answers with.
pub fn findings_json(findings: Vec<Finding>) -> Value
{
    let items: Vec<Value> = findings
        .into_iter()
        .map(|finding| {
            return json!({
                "id": one_line(&finding.id),
                "severity": severity_id(finding.severity),
                "category": finding.category,
                "title": one_line(&finding.title),
                "detail": bounded(finding.detail),
                "evidence": finding.evidence.into_iter().map(bounded).collect::<Vec<String>>(),
                "suppressed": finding.suppressed,
                "suggested_fix": finding.suggested_fix,
                "fact": finding.fact.map(|fact| return json!({ "label": one_line(&fact.label), "value": one_line(&fact.value) })),
            });
        })
        .collect();
    return json!({ "findings": items });
}
