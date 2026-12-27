//! The checklist as Markdown with a task box for each item.

use std::fmt::Write as _;
use super::ExportedChecklist;

pub(super) fn render(checklist: &ExportedChecklist) -> String
{
    let mut out = format!("# {}\n\n", escape(&checklist.title));
    for note in checklist.notes_to_read()
    {
        let _ = writeln!(out, "- {}", escape(note));
    }
    for group in &checklist.groups
    {
        let _ = write!(out, "\n## {} ({} of {})\n\n", escape(&group.name), group.done, group.total);
        for item in &group.items
        {
            let tick = if item.is_done == Some(true) { 'x' } else { ' ' };
            let _ = write!(out, "- [{tick}] {}", escape(&item.name));
            let remarks = item.remarks(&group.name);
            if !remarks.is_empty()
            {
                let _ = write!(out, " ({})", escape(&remarks.join(", ")));
            }
            if let Some(advice) = item.advice()
            {
                let _ = write!(out, " — {}", escape(&advice));
            }
            out.push('\n');
        }
        if group.items.is_empty()
        {
            out.push_str("Nothing listed.\n");
        }
    }
    return out;
}

/// Text that Markdown shows as it is: no emphasis, link, tag or heading.
fn escape(text: &str) -> String
{
    let mut out = String::with_capacity(text.len());
    for character in text.chars()
    {
        match character
        {
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '&' =>
            {
                out.push('\\');
                out.push(character);
            }
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    return out;
}
