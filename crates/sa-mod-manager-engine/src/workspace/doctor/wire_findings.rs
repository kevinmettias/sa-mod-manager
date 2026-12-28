//! Findings a package plugin answers with. The answer is untrusted: anything
//! the report could not show as a plain finding refuses the whole answer, and
//! the refusal is itself reported.

use super::{Fact, Finding, FindingDraft, Path, Severity};
use crate::capabilities::{PluginOperation, resolve_tool_plugin};
use crate::prelude::AppError;
use serde_json::Value;

/// The most findings one plugin call may return.
const MAX_FINDINGS: usize = 2048;
/// The most evidence lines one finding may carry.
const MAX_EVIDENCE_LINES: usize = 4096;
/// The longest text of any one finding field.
const MAX_TEXT_CHARS: usize = 32 * 1024;
/// The longest id or category.
const MAX_ID_CHARS: usize = 512;

#[derive(serde::Deserialize)]
struct WireFact
{
    label: String,
    value: String,
}

/// One finding as a plugin writes it.
#[derive(serde::Deserialize)]
struct WireFinding
{
    id: String,
    severity: String,
    category: String,
    title: String,
    detail: String,
    #[serde(default)]
    evidence: Vec<String>,
    #[serde(default)]
    suppressed: bool,
    #[serde(default)]
    suggested_fix: Option<String>,
    #[serde(default)]
    fact: Option<WireFact>,
}

/// The findings of a plugin's answer, or why the answer is refused.
pub(super) fn parse(response: &Value) -> Result<Vec<Finding>, AppError>
{
    return parse_all(response).map_err(AppError::Usage);
}

fn parse_all(response: &Value) -> Result<Vec<Finding>, String>
{
    if let Some(error) = response.get("error").filter(|error| return !error.is_null())
    {
        let reason = error.as_str().map_or_else(|| return error.to_string(), str::to_string);
        return Err(shortened(&reason));
    }
    let Some(items) = response.get("findings").and_then(Value::as_array) else
    {
        return Err("the plugin's answer has no `findings` list".to_string());
    };
    if items.len() > MAX_FINDINGS
    {
        return Err(format!(
            "the plugin answered with {} findings; at most {MAX_FINDINGS} are accepted",
            items.len()
        ));
    }
    return items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            return parse_one(item)
                .map_err(|reason| return format!("finding {index} of the plugin's answer {reason}"));
        })
        .collect();
}

fn parse_one(item: &Value) -> Result<Finding, String>
{
    let raw: WireFinding = serde::Deserialize::deserialize(item)
        .map_err(|error| return shortened(&format!("cannot be read: {error}")))?;
    let Some(severity) = Severity::from_id(&raw.severity) else
    {
        return Err(shortened(&format!(
            "has severity `{}`; use info, warning or error",
            raw.severity
        )));
    };
    for (field, text) in [("id", &raw.id), ("category", &raw.category), ("title", &raw.title)]
    {
        if text.trim().is_empty() || text.chars().any(char::is_control)
        {
            return Err(format!("needs a one-line `{field}`"));
        }
    }
    for (field, text) in [("id", &raw.id), ("category", &raw.category)]
    {
        if text.chars().count() > MAX_ID_CHARS
        {
            return Err(format!("has a `{field}` longer than {MAX_ID_CHARS} characters"));
        }
    }
    if let Some(fact) = &raw.fact
    {
        for (field, text) in [("label", &fact.label), ("value", &fact.value)]
        {
            if text.trim().is_empty() || text.chars().any(char::is_control) || text.chars().count() > MAX_ID_CHARS
            {
                return Err(format!("has a `fact` that needs a `{field}` of one line and at most {MAX_ID_CHARS} characters"));
            }
        }
        if severity != Severity::Info
        {
            return Err("has a `fact` and is no `info`".to_string());
        }
    }
    if raw.evidence.len() > MAX_EVIDENCE_LINES
    {
        return Err(format!("has more than {MAX_EVIDENCE_LINES} evidence lines"));
    }
    let texts = [&raw.title, &raw.detail].into_iter().chain(&raw.evidence).chain(&raw.suggested_fix);
    for text in texts
    {
        if text.chars().count() > MAX_TEXT_CHARS
        {
            return Err(format!("has a text longer than {MAX_TEXT_CHARS} characters"));
        }
    }
    return Ok(Finding {
        id: raw.id,
        severity,
        category: raw.category,
        title: raw.title,
        detail: raw.detail,
        evidence: raw.evidence,
        suppressed: raw.suppressed,
        put_aside: false,
        fact: raw.fact.map(|fact| return Fact::new(fact.label, fact.value)),
        install_from: None,
        suggested_fix: raw.suggested_fix,
    });
}

/// A plugin's own words, cut to what one line of a report holds.
fn shortened(text: &str) -> String
{
    return text
        .chars()
        .map(|character| return if character.is_control() { ' ' } else { character })
        .take(MAX_ID_CHARS)
        .collect();
}

/// The finding that says a plugin's checks are missing from the report.
pub(super) fn failure_finding(id: &str, title: &str, error: &AppError) -> Finding
{
    let mut findings = Vec::with_capacity(1);
    FindingDraft::new("package", id, Severity::Warning, title)
        .detail(shortened(&error.to_string()))
        .fix("Reinstall or update the package, then run the doctor again.")
        .push(&mut findings);
    return findings.remove(0);
}

/// What the shared tool plugin says about the tools around the game at
/// `game_root`. Packages that ship no such plugin add nothing.
pub(super) fn tool_findings(action: &str, game_root: &Path, mut payload: Value) -> Vec<Finding>
{
    if let Some(object) = payload.as_object_mut()
    {
        object.insert("action".to_string(), Value::String(action.to_string()));
    }
    return invoke_tool_plugin(game_root, &payload).unwrap_or_else(|error| {
        return vec![failure_finding(
            &format!("doctor.{action}_failed"),
            &format!("The `{action}` checks could not run"),
            &error,
        )];
    });
}

fn invoke_tool_plugin(game_root: &Path, payload: &Value) -> Result<Vec<Finding>, AppError>
{
    let Some(plugin) = resolve_tool_plugin(Some(game_root), PluginOperation::GameDoctors)? else
    {
        return Ok(Vec::new());
    };
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        game_root,
        PluginOperation::GameDoctors.id(),
        payload,
    )?;
    return parse(&response);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use serde_json::json;

    fn finding(change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Value
    {
        let mut item = json!({
            "id": "game.exe",
            "severity": "info",
            "category": "bootstrap",
            "title": "Executable found",
            "detail": "game.exe",
        });
        change(item.as_object_mut().expect("the fixture is an object"));
        return json!({ "findings": [item] });
    }

    #[test]
    fn a_fact_belongs_to_a_finding_with_nothing_wrong()
    {
        let with_fact = |severity: &str, value: &str| return parse(&finding(|item| {
            item.insert("severity".to_string(), json!(severity));
            item.insert("fact".to_string(), json!({ "label": "Program", "value": value }));
        }));
        let parsed = with_fact("info", "Game.exe").expect("the answer is accepted");
        assert_eq!(parsed.first().and_then(|finding| return finding.fact.clone()), Some(Fact::new("Program", "Game.exe")));
        assert!(with_fact("warning", "Game.exe").is_err());
        assert!(with_fact("info", "two\nlines").is_err());
        assert!(with_fact("info", " ").is_err());
    }

    #[test]
    fn a_complete_finding_keeps_every_field()
    {
        let parsed = parse(&finding(|item| {
            item.insert("severity".to_string(), json!("warning"));
            item.insert("evidence".to_string(), json!(["one", "two"]));
            item.insert("suppressed".to_string(), json!(true));
            item.insert("suggested_fix".to_string(), json!("Reinstall."));
        }))
        .expect("a complete finding is accepted");
        let [only] = parsed.as_slice() else
        {
            panic!("one finding was sent: {parsed:?}");
        };
        assert_eq!(only.severity, Severity::Warning);
        assert_eq!(only.evidence, ["one", "two"]);
        assert!(only.suppressed);
        assert_eq!(only.suggested_fix.as_deref(), Some("Reinstall."));
    }

    #[test]
    fn an_answer_the_report_cannot_show_is_refused()
    {
        let refused = [
            json!({}),
            json!({ "findings": {} }),
            json!({ "findings": [7] }),
            json!({ "error": "unknown action", "findings": [] }),
            json!({ "findings": vec![json!({}); MAX_FINDINGS + 1] }),
            finding(|item| {
                item.remove("title");
            }),
            finding(|item| {
                item.insert("severity".to_string(), json!("fatal"));
            }),
            finding(|item| {
                item.insert("id".to_string(), json!(" "));
            }),
            finding(|item| {
                item.insert("title".to_string(), json!("two\nlines"));
            }),
            finding(|item| {
                item.insert("detail".to_string(), json!("x".repeat(MAX_TEXT_CHARS + 1)));
            }),
            finding(|item| {
                item.insert("evidence".to_string(), json!(vec!["line"; MAX_EVIDENCE_LINES + 1]));
            }),
        ];
        for answer in refused
        {
            let reason = parse(&answer).expect_err("a malformed answer is refused").to_string();
            assert!(reason.chars().count() < MAX_ID_CHARS * 2, "{reason}");
        }
    }
}
