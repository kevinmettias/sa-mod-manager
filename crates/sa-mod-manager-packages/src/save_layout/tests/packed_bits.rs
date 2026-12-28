//! An array whose elements are single bits of the bytes.

use super::*;

fn flags(array: &str) -> String
{
    return format!("[[format]]\nid = \"flags\"\nmatch = {{ size = 3 }}\nendian = \"little\"\n\n[[format.array]]\npath = \"bought\"\nat = 1\n{array}\n");
}

fn values(array: &str, bytes: &[u8]) -> Vec<serde_json::Value>
{
    let layout = parse_save_layout(&flags(array)).expect("a packed array");
    let annotated = layout.match_file("save", bytes.len() as u64).expect("format matches").interpret(bytes).expect("interpret");
    return annotated.fields.into_iter().filter(|field| return field.path.starts_with("bought[")).map(|field| return field.value).collect();
}

#[test]
fn packed_array_reads_one_element_from_each_bit_and_goes_on_in_the_next_byte()
{
    let single = values("count = 10\npacked = true\nelement = { type = \"bits\" }", &[0xFF, 0b1000_0101, 0b0000_0010]);
    let expected: Vec<serde_json::Value> = [1, 0, 1, 0, 0, 0, 0, 1, 0, 1].into_iter().map(|bit| return serde_json::json!(bit)).collect();
    assert_eq!(single, expected);

    let pairs = values("count = 5\npacked = true\nelement = { type = \"bits\", bit_count = 2 }", &[0xFF, 0b1000_0101, 0b0000_0010]);
    let expected: Vec<serde_json::Value> = [1, 1, 0, 2, 2].into_iter().map(|pair| return serde_json::json!(pair)).collect();
    assert_eq!(pairs, expected);
}

#[test]
fn packed_array_changes_one_bit_and_leaves_its_neighbours()
{
    let edit = "count = 9\npacked = true\nelement = { type = \"bits\", edit = { min = 0, max = 1 }, confidence = \"verified\" }";
    let layout = parse_save_layout(&flags(edit)).expect("a packed array that takes an edit");
    let mut bytes = vec![0xFF, 0b1000_0001, 0b1111_1110];
    let annotated = layout.match_file("save", 3).expect("format matches").interpret(&bytes).expect("interpret");
    for (path, expected) in [("bought[3]", [0xFF, 0b1000_1001, 0b1111_1110]), ("bought[8]", [0xFF, 0b1000_1001, 0b1111_1111])]
    {
        let field = annotated.fields.iter().find(|field| return field.path == path).expect("the element");
        let bounds = field.edit.as_ref().expect("the element takes an edit");
        let place = field.offset..field.offset + field.length;
        let kept = bytes.get_mut(place).expect("the element is in the save");
        let encoded = encode::encode_field_value(field, bounds, Endian::Little, "1", kept).expect("encode");
        kept.copy_from_slice(&encoded);
        assert_eq!(bytes, expected, "{path}");
    }
}

#[test]
fn packed_array_ends_with_the_save_and_refuses_what_it_cannot_place()
{
    let layout = parse_save_layout(&flags("count = 17\npacked = true\nelement = { type = \"bits\" }")).expect("a packed array");
    let error = layout.match_file("save", 3).expect("format matches").interpret(&[0, 0, 0]).expect_err("the 17th bit is in a fourth byte");
    assert!(error.to_string().contains("run past"), "{error}");

    for (array, words) in [
        ("count = 2\npacked = true\nelement = { type = \"u8\" }", "is for elements of"),
        ("count = 2\npacked = true\nelement = { type = \"bits\", bit_count = 3 }", "1, 2 or 4"),
        ("count = 2\nstride = 1\npacked = true\nelement = { type = \"bits\" }", "takes no `stride`"),
        ("count = 2\npacked = true\nelement = { type = \"bits\", bit_offset = 1 }", "takes no `stride`"),
        ("count = 2\npacked = true\nelement = { fields = [ { path = \"on\", at = 0, type = \"bits\" } ] }", "is for elements of"),
    ]
    {
        let message = parse_error_message(&flags(array));
        assert!(message.contains(words), "{array}: {message}");
    }
}
