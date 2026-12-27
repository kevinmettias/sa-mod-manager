//! The checklist as a table: one line for each item, for a spreadsheet.

use super::ExportedChecklist;
use super::super::story::ItemStanding;

const HEADINGS: [&str; 9] =
    ["category", "item", "state", "district", "distance", "needed for the game's 100%", "in the story", "category id", "item id"];

/// What tells a spreadsheet that the text is UTF-8.
const UTF8_MARK: char = '\u{feff}';

pub(super) fn render(checklist: &ExportedChecklist) -> String
{
    let mut out = line(HEADINGS.iter().map(|heading| return cell(heading)));
    for item in checklist.groups.iter().flat_map(|group| return group.items.iter())
    {
        out.push_str(&line([
            cell(&item.category),
            cell(&item.name),
            cell(item.state()),
            cell(item.district().unwrap_or_default()),
            item.distance().map(|distance| return format!("{distance:.0}")).unwrap_or_default(),
            item.is_needed.map(|needed| return if needed { "yes" } else { "no" }.to_string()).unwrap_or_default(),
            cell(&item.standing.as_ref().map(ItemStanding::in_words).unwrap_or_default()),
            cell(&item.category_id),
            cell(&item.id),
        ]
        .into_iter()));
    }
    // Some readers take the mark for part of the first heading.
    if !out.is_ascii()
    {
        out.insert(0, UTF8_MARK);
    }
    return out;
}

fn line(cells: impl Iterator<Item = String>) -> String
{
    let mut line = cells.collect::<Vec<String>>().join(",");
    line.push_str("\r\n");
    return line;
}

/// One text cell. A spreadsheet takes a text that starts like a formula for
/// one, so such a text gets an apostrophe in front.
fn cell(text: &str) -> String
{
    let is_formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if is_formula { format!("'{text}") } else { text.to_string() };
    if text.contains(['"', ',', '\n', '\r'])
    {
        return format!("\"{}\"", text.replace('"', "\"\""));
    }
    return text;
}
