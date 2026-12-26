use super::*;
use crate::capabilities::parse_save_layout;
use crate::capabilities::save_layout::annotated::ByteRange;

const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { name_glob = "*.demo", size = 24 }
endian = "little"

[format.checksum]
algorithm = "sum32"
store = { at = 20, type = "u32" }
covers = { from = 0, to = "store" }

[[format.field]]
path = "player.cash"
at = 4
type = "i32"
scale = 0.01
unit = "USD"
category = "player"
description = "Cash in cents."
confidence = "documented"
source = "synthetic"

[[format.field]]
path = "player.weapon[0].type"
at = 8
type = "u16"
category = "player"
description = "Weapon type."
confidence = "documented"
source = "synthetic"

[[format.field]]
path = "flags.active"
at = 10
type = "bool8"
category = "flags"
description = "Active flag."
confidence = "verified"
source = "synthetic"

[[format.region]]
path = "block.extra"
from = 12
to = 16
category = "extra"
description = "Extra region."
source = "synthetic"
"#;

fn fixture_bytes() -> Vec<u8>
{
    return vec![
        0xDE, 0xAD, 0xBE, 0xEF, 0x83, 0x09, 0x41, 0x00, 0x05, 0x00, 0x01, 0x99, 0x01, 0x02,
        0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
}

fn interpret(bytes: &[u8]) -> AnnotatedLayout
{
    let layout = parse_save_layout(LAYOUT).expect("layout parses");
    let save_format = layout.match_file("sample.demo", 24).expect("format matches");
    return save_format.interpret(bytes).expect("interpret");
}

fn build_view() -> (RawView, Vec<u8>)
{
    let bytes = fixture_bytes();
    let annotated = interpret(&bytes);
    return (RawView::build(bytes.clone(), annotated), bytes);
}

#[test]
fn raw_view_styles_colours_field_tree_and_rows()
{
    let (view, _) = build_view();
    let unmapped = view.style_at(0);
    assert!(!unmapped.mapped);
    assert_eq!(unmapped.category, "unmapped");
    assert_eq!(unmapped.field_index, None);
    assert!(unmapped.checksum.covered);

    let cash = view.style_at(4);
    assert!(cash.mapped);
    assert_eq!(cash.field_index, Some(0));
    assert_eq!(cash.category, "player");
    assert_eq!(cash.depth, 1);
    let weapon = view.style_at(8);
    assert_eq!(weapon.field_index, Some(1));
    assert_eq!(weapon.depth, 3);
    assert!(weapon.color.0 <= cash.color.0);
    assert!(weapon.color.1 <= cash.color.1);
    assert!(weapon.color.2 <= cash.color.2);

    let region = view.style_at(12);
    assert!(region.mapped);
    assert_eq!(region.field_index, None);
    assert_eq!(region.category, "extra");
    assert!(view.style_at(20).checksum.store);
    assert!(view.style_at(23).checksum.store);
    assert!(!view.style_at(19).checksum.store);

    let tree = view.field_tree();
    let labels: Vec<&str> = tree.iter().map(|node| node.label.as_str()).collect();
    assert_eq!(labels, vec!["player", "flags"]);
    let player = tree.first().expect("player node");
    let player_labels: Vec<&str> = player.children.iter().map(|node| node.label.as_str()).collect();
    assert_eq!(player_labels, vec!["cash", "weapon"]);
    let weapon = player.children.get(1).expect("weapon node");
    let indexed = weapon.children.first().expect("indexed node");
    assert_eq!(indexed.label, "[0]");
    let leaf = indexed.children.first().expect("type leaf");
    assert_eq!(leaf.label, "type");
    assert_eq!(leaf.field_index, Some(1));
    let flags = tree.get(1).expect("flags node");
    assert_eq!(flags.children.first().expect("active leaf").field_index, Some(2));

    assert_eq!(view.rows.len(), 2);
    let first = view.rows.first().expect("first row");
    assert_eq!(first.offset, 0);
    assert_eq!(first.bytes.len(), 16);
    assert_eq!(first.utf16.chars().count(), 8);
}

#[test]
fn raw_view_search_matches_stored_value_path_and_hex_pattern()
{
    let (view, _) = build_view();
    let stored = view.search("4262275");
    assert!(
        stored
            .iter()
            .any(|hit| hit.kind == "value"
                && hit.offset == 4
                && hit.length == 4
                && hit.field_path.as_deref() == Some("player.cash")),
        "{stored:?}"
    );
    let path = view.search("weapon[0]");
    assert!(
        path.iter()
            .any(|hit| hit.kind == "path" && hit.field_path.as_deref() == Some("player.weapon[0].type")),
        "{path:?}"
    );
    let pattern = view.search("83 09 41");
    assert!(
        pattern
            .iter()
            .any(|hit| hit.kind == "pattern" && hit.offset == 4 && hit.length == 3),
        "{pattern:?}"
    );
    assert_eq!(view.search("").len(), 0);
}

#[test]
fn raw_view_numeric_inspector_reports_literal_widths()
{
    let (view, _) = build_view();
    let first = view.inspect_numeric(0);
    assert_eq!(first.offset, 0);
    assert_eq!(first.u8, Some(0xDE));
    assert_eq!(first.i8, Some(-34));
    assert_eq!(first.little.u16, Some(0xADDE));
    assert_eq!(first.big.u16, Some(0xDEAD));
    assert_eq!(first.little.i16, Some(-21026));
    assert_eq!(first.big.i16, Some(-8531));
    assert_eq!(first.little.u32, Some(0xEFBE_ADDE));
    assert_eq!(first.big.u32, Some(0xDEAD_BEEF));
    let from_cash = view.inspect_numeric(4);
    assert_eq!(from_cash.little.u32, Some(4_262_275));
    assert_eq!(from_cash.little.i32, Some(4_262_275));
    assert_eq!(from_cash.little.f32.map(f32::to_bits), Some(0x0041_0983));
}

#[test]
fn raw_view_diff_lists_changed_fields_and_unmapped_ranges()
{
    let left_bytes = fixture_bytes();
    let mut right_bytes = left_bytes.clone();
    if let Some(slot) = right_bytes.get_mut(4)
    {
        *slot = 0x84;
    }
    if let Some(slot) = right_bytes.get_mut(16)
    {
        *slot = 0xFF;
    }
    let left = interpret(&left_bytes);
    let right = interpret(&right_bytes);
    let view = RawView::build_with_diff(left_bytes.clone(), left, &right_bytes, &right);
    let diff = view.diff.as_ref().expect("diff");
    assert_eq!(
        diff.changed_ranges,
        vec![ByteRange { from: 4, to: 5 }, ByteRange { from: 16, to: 17 }]
    );
    assert_eq!(diff.changed_fields.len(), 1);
    let changed = diff.changed_fields.first().expect("changed field");
    assert_eq!(changed.path, "player.cash");
    assert_eq!(changed.offset, 4);
    assert_eq!(changed.length, 4);
    assert!(changed.left.is_some());
    assert!(changed.right.is_some());
    assert_eq!(
        diff.changed_unmapped_ranges,
        vec![ByteRange { from: 16, to: 17 }]
    );
    assert!(view.style_at(4).changed);
    assert!(view.style_at(16).changed);
    assert!(!view.style_at(5).changed);
}

/// Two fields can be bits of one byte; only the one that changed is listed.
#[test]
fn raw_view_diff_leaves_out_the_unchanged_bits_of_a_changed_byte()
{
    let bits = |name: &str, offset: u8| {
        return format!(
            "\n[[format.field]]\npath = \"flags.{name}\"\nat = 17\ntype = \"bits\"\nbit_offset = {offset}\nbit_count = 1\n"
        );
    };
    let text = format!("{LAYOUT}{}{}", bits("first", 0), bits("second", 1));
    let layout = parse_save_layout(&text).expect("layout parses");
    let save_format = layout.match_file("sample.demo", 24).expect("format matches");
    let left_bytes = fixture_bytes();
    let mut right_bytes = left_bytes.clone();
    *right_bytes.get_mut(17).expect("byte 17") = 0b10;
    let left = save_format.interpret(&left_bytes).expect("interpret");
    let right = save_format.interpret(&right_bytes).expect("interpret");
    let view = RawView::build_with_diff(left_bytes, left, &right_bytes, &right);
    let paths: Vec<String> =
        view.diff.expect("diff").changed_fields.into_iter().map(|field| return field.path).collect();
    assert_eq!(paths, ["flags.second"]);
}

#[test]
fn raw_view_html_contains_one_highlighted_span_per_field_and_no_network()
{
    let (view, _) = build_view();
    let html = view.html("demo raw");
    assert_eq!(
        html.matches("class=\"fh\"").count(),
        view.annotated.fields.len()
    );
    assert!(!html.contains("http://"));
    assert!(!html.contains("https://"));
    assert!(html.contains("<style>"));
    assert!(html.contains("<script"));
    assert!(html.contains("background:#"));
    assert!(html.contains("player.cash"));
    assert!(html.contains("player.weapon[0].type"));
    assert!(html.contains("flags.active"));
    assert!(html.contains("class=\"b u c\""));
    assert!(html.contains("class=\"b u v\""));

    let right_bytes = {
        let mut bytes = fixture_bytes();
        if let Some(slot) = bytes.get_mut(16)
        {
            *slot = 0x77;
        }
        bytes
    };
    let right = interpret(&right_bytes);
    let diff_view = RawView::build_with_diff(fixture_bytes(), interpret(&fixture_bytes()), &right_bytes, &right);
    let diff_html = diff_view.html("demo diff");
    assert_eq!(
        diff_html.matches("class=\"fh\"").count(),
        diff_view.annotated.fields.len()
    );
    assert!(diff_html.contains("id=\"diff\""));
    assert!(diff_html.contains("changed unmapped"));
    assert!(diff_html.contains("class=\"b u v d\""));
}
