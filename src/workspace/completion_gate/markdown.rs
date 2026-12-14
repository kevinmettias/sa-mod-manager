//! Renders a completion gate report as Markdown.

use super::CompletionGateReport;

/// Markdown rendering for `report gate` and the support bundle's sibling.
pub(crate) fn render_completion_gate_markdown(report: &CompletionGateReport) -> String
{
    let mut text = format!(
        "# Completion gate: {} ({})\n\nGame root: {}\n\nGenerated (unix): {}\n\n",
        report.profile,
        report.adapter.as_deref().unwrap_or("unknown adapter"),
        report.game_root,
        report.generated_unix
    );
    for item in &report.items
    {
        text.push_str(&format!(
            "- [{}] **{}** — {}\n",
            item.status.label(),
            item.title,
            item.detail
        ));
        for evidence in &item.evidence
        {
            text.push_str(&format!("  - {evidence}\n"));
        }
    }
    text.push_str(&format!(
        "\nSummary: {} ok, {} attention, {} blocked, {} manual, {} unknown\n",
        report.summary.ok,
        report.summary.attention,
        report.summary.blocked,
        report.summary.manual,
        report.summary.unknown
    ));
    return text;
}
