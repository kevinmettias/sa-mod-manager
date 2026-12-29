//! What each format makes of names that mean something in it, and which files
//! are refused.

use super::*;

/// A name that is markup, Markdown, a quoted cell and the end of an attribute.
const NASTY: &str = "<script>alert(1)</script> \"Big\" *Smoke's* [x](y), & co";

fn item(id: &str, name: &str, is_done: Option<bool>) -> ExportedItem
{
    return ExportedItem {
        category_id: "tags".to_string(),
        category: "Tags".to_string(),
        id: id.to_string(),
        name: name.to_string(),
        is_done,
        place: Some(KnownPlace { area: Some("Harbour".to_string()), region: Some("Old Town".to_string()), beside: None, distance: Some(12.6), near: None }),
        is_needed: Some(true),
        standing: None,
    };
}

fn checklist(items: Vec<ExportedItem>) -> ExportedChecklist
{
    return ExportedChecklist {
        package: "demo".to_string(),
        title: "A & B checklist".to_string(),
        notes: vec!["Save: <one>.sav".to_string()],
        groups: vec![ExportedGroup { name: "Tags".to_string(), done: 1, total: 100, items }],
    };
}

#[test]
fn a_page_shows_names_as_text_and_loads_nothing()
{
    let page = checklist(vec![item("a\" onclick=\"x", NASTY, Some(true)), item("b", "B", None)]).render(ExportFormat::Html);
    let escaped = "&lt;script&gt;alert(1)&lt;/script&gt; &quot;Big&quot; *Smoke&#39;s* [x](y), &amp; co";
    assert!(page.contains(&format!("<span class=\"name\">{escaped}</span>")), "{page}");
    assert!(page.contains("data-item=\"tags:a&quot; onclick=&quot;x\" checked>"), "the id cannot end its attribute");
    assert!(page.contains("<title>A &amp; B checklist</title>") && page.contains("Save: &lt;one&gt;.sav"));
    assert_eq!(page.matches("<script>").count(), 1, "the page's own script and no other");
    assert_eq!(page.matches(" checked>").count(), 1, "a box the save does not record is not ticked");
    assert!(page.contains("Harbour, 13 away, not recorded in the save"));
    assert!(page.contains("name=\"viewport\"") && page.contains("default-src 'none'"));
    assert!(page.contains("Clear my ticks"), "another playthrough starts without the ticks of this one");
    for outside in ["http:", "https:", " src=", "href=", "url(", "@import"]
    {
        assert!(!page.contains(outside), "the page asks for {outside}");
    }
}

#[test]
fn markdown_has_a_box_for_each_item_and_no_markup_from_a_name()
{
    let text = checklist(vec![item("a", NASTY, Some(true)), item("b", "B", Some(false))]).render(ExportFormat::Markdown);
    let heading = "# A \\& B checklist\n\n- Save: \\<one\\>.sav\n- Distances are from where the player was, in the game's own units\n";
    assert!(text.starts_with(&format!("{heading}\n## Tags (1 of 100)\n\n")), "{text}");
    assert!(
        text.contains("- [x] \\<script\\>alert(1)\\</script\\> \"Big\" \\*Smoke's\\* \\[x\\](y), \\& co (Harbour, 13 away)\n"),
        "{text}"
    );
    assert!(text.contains("- [ ] B (Harbour, 13 away)\n"));
    let empty = checklist(Vec::new()).render(ExportFormat::Markdown);
    assert!(empty.ends_with("Nothing listed.\n") && !empty.contains("Distances"));
}

#[test]
fn a_table_quotes_its_cells_and_makes_no_formula_of_a_name()
{
    let items = vec![item("a", NASTY, Some(true)), item("b", "=HYPERLINK(1)", None), item("c", "Zoë", Some(false))];
    let table = checklist(items).render(ExportFormat::Csv);
    let lines: Vec<&str> = table.split_terminator("\r\n").collect();
    assert_eq!(lines.first(), Some(&"\u{feff}category,item,state,district,distance,needed for the game's 100%,in the story,category id,item id"));
    let quoted = "Tags,\"<script>alert(1)</script> \"\"Big\"\" *Smoke's* [x](y), & co\",done,Harbour,13,yes,,tags,a";
    assert_eq!(lines.get(1), Some(&quoted));
    assert_eq!(lines.get(2), Some(&"Tags,'=HYPERLINK(1),not recorded,Harbour,13,yes,,tags,b"));
    assert_eq!(lines.get(3), Some(&"Tags,Zoë,missing,Harbour,13,yes,,tags,c"));
    assert_eq!(lines.len(), 4);
}

#[test]
fn a_heading_is_not_repeated_beside_each_item()
{
    let mut listed = item("a", "A", Some(false));
    assert_eq!(listed.remarks("Tags"), ["Harbour", "13 away"]);
    assert_eq!(listed.remarks("Harbour"), ["Tags", "13 away"]);
    listed.name = "Harbour, tag 3".to_string();
    assert_eq!(listed.remarks("Tags"), ["13 away"], "the name says where it is");
    listed.place = None;
    assert!(listed.remarks("Tags").is_empty());
}

#[test]
fn the_name_of_the_file_chooses_the_format()
{
    let format = |name: &str| return ExportFormat::of_file(Path::new(name));
    assert_eq!(format("list.MD").expect("Markdown"), ExportFormat::Markdown);
    assert_eq!(format("list.csv").expect("a table"), ExportFormat::Csv);
    assert_eq!(format("a.b/list.htm").expect("a page"), ExportFormat::Html);
    for other in ["list", "list.txt", "list.csv.bak"]
    {
        assert!(format(other).expect_err("no such format").to_string().contains(".md, .csv or .html"));
    }
}
