//! Bit fields of one record that share a byte.

use super::*;

/// One two-byte record whose fields are given by the test.
fn flag_record(endian: &str, fields: &str) -> String
{
    return format!(
        "[[format]]\nid = \"flags\"\nmatch = {{ size = 2 }}\nendian = \"{endian}\"\n\n[[format.array]]\npath = \"record\"\nat = 0\ncount = 1\nstride = 2\nelement = {{ fields = [ {fields} ] }}\n"
    );
}

#[test]
fn save_layout_lets_bit_fields_share_a_byte_when_their_bits_differ()
{
    let open = r#"{ path = "open", at = 0, type = "bits", bit_offset = 0, bit_count = 1 }"#;
    let medal = r#"{ path = "medal", at = 0, type = "bits", bit_offset = 1, bit_count = 2 }"#;
    let layout = parse_save_layout(&flag_record("little", &format!("{open}, {medal}")))
        .expect("bits 0 and 1 to 2 of one byte");
    let annotated = layout
        .match_file("save", 2)
        .expect("format matches")
        .interpret(&[0b0000_0100, 0])
        .expect("interpret");
    let value = |path: &str| {
        return annotated.fields.iter().find(|field| return field.path == path).map(|field| return field.value.clone());
    };
    assert_eq!(value("record[0].open"), Some(serde_json::json!(0)));
    assert_eq!(value("record[0].medal"), Some(serde_json::json!(2)));

    let shared = r#"{ path = "late", at = 0, type = "bits", bit_offset = 2, bit_count = 3 }"#;
    let message = parse_error_message(&flag_record("little", &format!("{medal}, {shared}")));
    assert!(message.contains("`medal` and `late` overlap"), "{message}");
    let whole = r#"{ path = "byte", at = 0, type = "u8" }"#;
    let message = parse_error_message(&flag_record("little", &format!("{medal}, {whole}")));
    assert!(message.contains("`medal` and `byte` overlap"), "{message}");

    // The low byte of a two-byte field is its first byte in a little-endian
    // save and its last in a big-endian one.
    let low = r#"{ path = "low", at = 0, type = "bits", length = 2, bit_offset = 0, bit_count = 8 }"#;
    let second = r#"{ path = "second", at = 1, type = "u8" }"#;
    parse_save_layout(&flag_record("little", &format!("{low}, {second}")))
        .expect("the low byte comes first");
    let message = parse_error_message(&flag_record("big", &format!("{low}, {second}")));
    assert!(message.contains("`low` and `second` overlap"), "{message}");
}
