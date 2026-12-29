use super::*;
use super::annotated::{AnnotatedField, ByteRange, Confidence, Endian, FieldType};

mod packed_bits;
mod shared_bits;

const BASIC_LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { name_glob = "*.demo", size = 16 }
endian = "little"

[[format.field]]
path = "player.cash"
at = 0x4
type = "i32"
scale = 0.5
unit = "USD"
category = "player"
description = "Scaled integer."
confidence = "documented"
source = "synthetic"
edit = { min = -2000000000, max = 2000000000 }
in_file_name = false

[[format.field]]
path = "flags.active"
at = 8
type = "bool8"
category = "flags"

[[format.field]]
path = "signed"
at = 9
type = "i8"
"#;

fn parse_layout(text: &str) -> SaveLayout
{
    return parse_save_layout(text).expect("layout parses");
}

fn field_by_path<'a>(layout: &'a AnnotatedLayout, path: &str) -> &'a AnnotatedField
{
    return layout
        .fields
        .iter()
        .find(|field| field.path == path)
        .expect("annotated field exists");
}

fn parse_error_message(text: &str) -> String
{
    return match parse_save_layout(text)
    {
        Ok(_) => panic!("layout should be refused"),
        Err(err) => err.to_string(),
    };
}

#[test]
fn save_layout_interprets_basic_fields_with_literals_and_unmapped_ranges()
{
    let layout = parse_layout(BASIC_LAYOUT);
    assert_eq!(layout.formats().len(), 1);
    let save_format = layout.match_file("PLAYER-1.DEMO", 16).expect("format matches");
    assert_eq!(save_format.id(), "demo");
    assert!(layout.match_file("player-1.demo", 15).is_none());
    assert!(layout.match_file("player-1.other", 16).is_none());

    let ambiguous = parse_layout(
        "[[format]]\nid = \"first\"\nmatch = { name_glob = \"*.demo\" }\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n\n[[format]]\nid = \"second\"\nmatch = { size = 16 }\nendian = \"little\"\n\n[[format.field]]\npath = \"b\"\nat = 0\ntype = \"u8\"\n",
    );
    assert!(
        ambiguous.match_file("player-1.demo", 16).is_none(),
        "two formats claiming one file is ambiguous, not a first-match choice"
    );

    let bytes = vec![
        0, 0, 0, 0, 5, 0, 0, 0, 1, 0xFE, 0, 0, 0, 0, 0, 0,
    ];
    let annotated = save_format.interpret(&bytes).expect("interpret");

    assert_eq!(annotated.format, "demo");
    assert_eq!(annotated.endian, Endian::Little);
    assert_eq!(annotated.file_size, 16);
    assert_eq!(annotated.struct_size, None);
    assert!(annotated.package.is_none());

    let cash = field_by_path(&annotated, "player.cash");
    assert_eq!(cash.offset, 4);
    assert_eq!(cash.length, 4);
    assert_eq!(cash.kind, FieldType::I32);
    assert_eq!(cash.raw_bytes, vec![5, 0, 0, 0]);
    assert_eq!(cash.value, serde_json::json!(2.5));
    assert_eq!(cash.unit, "USD");
    assert_eq!(cash.category, "player");
    assert_eq!(cash.description, "Scaled integer.");
    assert_eq!(cash.confidence, Confidence::Documented);
    assert_eq!(cash.source, "synthetic");
    assert!(!cash.in_file_name);
    let edit = cash.edit.as_ref().expect("edit bounds");
    assert_eq!(edit.min, Some(serde_json::Number::from(-2_000_000_000)));
    assert_eq!(edit.max, Some(serde_json::Number::from(2_000_000_000)));

    let active = field_by_path(&annotated, "flags.active");
    assert_eq!(active.value, serde_json::json!(true));
    let signed = field_by_path(&annotated, "signed");
    assert_eq!(signed.value, serde_json::json!(-2));

    assert_eq!(
        annotated.unmapped_ranges,
        vec![
            ByteRange { from: 0, to: 4 },
            ByteRange { from: 10, to: 16 },
        ]
    );
}

#[test]
fn save_layout_decodes_every_listed_type()
{
    let text = r#"
[[format]]
id = "types"
match = { size = 32 }
endian = "little"

[[format.field]]
path = "f.u8"
at = 0
type = "u8"

[[format.field]]
path = "f.i8"
at = 1
type = "i8"

[[format.field]]
path = "f.u16"
at = 2
type = "u16"

[[format.field]]
path = "f.i16"
at = 4
type = "i16"

[[format.field]]
path = "f.u32"
at = 6
type = "u32"

[[format.field]]
path = "f.i32"
at = 10
type = "i32"

[[format.field]]
path = "f.f32"
at = 14
type = "f32"

[[format.field]]
path = "f.bool8"
at = 18
type = "bool8"

[[format.field]]
path = "f.bits"
at = 19
type = "bits"
length = 1
bit_offset = 4
bit_count = 4

[[format.field]]
path = "f.ascii"
at = 20
type = "ascii"
length = 4

[[format.field]]
path = "f.utf16le"
at = 24
type = "utf16le"
length = 4

[[format.field]]
path = "f.bytes"
at = 28
type = "bytes"
length = 4
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("anything.bin", 32).expect("format matches");
    let bytes = vec![
        200, 0xFB, 0x34, 0x12, 0xFE, 0xFF, 0xEF, 0xCD, 0xAB, 0x89, 0x60, 0x79, 0xFE, 0xFF, 0x00,
        0x00, 0xC0, 0x3F, 0x01, 0xA5, b'o', b'k', 0, b'!', 0x5A, 0x00, 0x21, 0x00, 0x00, 0x01,
        0xFE, 0xFF,
    ];

    let annotated = save_format.interpret(&bytes).expect("interpret");

    assert_eq!(field_by_path(&annotated, "f.u8").value, serde_json::json!(200));
    assert_eq!(field_by_path(&annotated, "f.i8").value, serde_json::json!(-5));
    assert_eq!(field_by_path(&annotated, "f.u16").value, serde_json::json!(4660));
    assert_eq!(field_by_path(&annotated, "f.i16").value, serde_json::json!(-2));
    assert_eq!(
        field_by_path(&annotated, "f.u32").value,
        serde_json::json!(2_309_737_967u64)
    );
    assert_eq!(field_by_path(&annotated, "f.i32").value, serde_json::json!(-100_000));
    assert_eq!(field_by_path(&annotated, "f.f32").value, serde_json::json!(1.5));
    assert_eq!(field_by_path(&annotated, "f.bool8").value, serde_json::json!(true));
    assert_eq!(field_by_path(&annotated, "f.bits").value, serde_json::json!(10));
    assert_eq!(field_by_path(&annotated, "f.ascii").value, serde_json::json!("ok"));
    assert_eq!(field_by_path(&annotated, "f.utf16le").value, serde_json::json!("Z!"));
    assert_eq!(field_by_path(&annotated, "f.bytes").value, serde_json::json!("0001feff"));
    assert_eq!(field_by_path(&annotated, "f.ascii").offset, 20);
    assert_eq!(field_by_path(&annotated, "f.ascii").length, 4);
    assert_eq!(field_by_path(&annotated, "f.bytes").raw_bytes, vec![0x00, 0x01, 0xFE, 0xFF]);
}

#[test]
fn save_layout_resolves_arrays_regions_and_field_driven_counts()
{
    let text = r#"
[[format]]
id = "arrays"
match = { name_glob = "*.arr", size = 24 }
endian = "little"

[[format.field]]
path = "count"
at = 0
type = "u8"

[[format.field]]
path = "bits_field"
at = 1
type = "bits"
length = 1
bit_offset = 2
bit_count = 3

[[format.array]]
path = "flags"
at = 2
count = { field = "count" }
stride = 1
element = { type = "bool8", category = "flag" }

[[format.array]]
path = "items"
at = 8
count = 2
stride = 4
element = { fields = [ { path = "id", at = 0, type = "u16" }, { path = "score", at = 2, type = "u8" } ] }

[[format.region]]
path = "payload.extra"
from = 16
to = 20
category = "extra"
description = "Unmapped region."
source = "synthetic"
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("save.arr", 24).expect("format matches");
    let bytes = vec![
        3, 0x0C, 1, 0, 1, 0, 0, 0, 0x02, 0x01, 7, 0, 0xFF, 0x00, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    let annotated = save_format.interpret(&bytes).expect("interpret");

    assert_eq!(field_by_path(&annotated, "bits_field").value, serde_json::json!(3));
    assert_eq!(field_by_path(&annotated, "flags[0]").value, serde_json::json!(true));
    assert_eq!(field_by_path(&annotated, "flags[1]").value, serde_json::json!(false));
    assert_eq!(field_by_path(&annotated, "flags[2]").value, serde_json::json!(true));
    assert_eq!(field_by_path(&annotated, "flags[0]").category, "flag");
    assert_eq!(field_by_path(&annotated, "items[0].id").value, serde_json::json!(258));
    assert_eq!(field_by_path(&annotated, "items[0].score").value, serde_json::json!(7));
    assert_eq!(field_by_path(&annotated, "items[1].id").value, serde_json::json!(255));
    assert_eq!(field_by_path(&annotated, "items[1].score").value, serde_json::json!(9));
    assert_eq!(field_by_path(&annotated, "items[1].score").offset, 14);

    assert_eq!(annotated.arrays.len(), 2);
    assert_eq!(annotated.arrays.first().expect("flags array").path, "flags");
    assert_eq!(annotated.arrays.first().expect("flags array").count, 3);
    assert_eq!(annotated.arrays.first().expect("flags array").stride, 1);
    assert_eq!(annotated.arrays.get(1).expect("items array").offset, 8);

    assert_eq!(annotated.regions.len(), 1);
    let region = annotated.regions.first().expect("region");
    assert_eq!(region.path, "payload.extra");
    assert_eq!(region.from, 16);
    assert_eq!(region.to, 20);

    assert_eq!(
        annotated.unmapped_ranges,
        vec![
            ByteRange { from: 5, to: 8 },
            ByteRange { from: 11, to: 12 },
            ByteRange { from: 15, to: 16 },
            ByteRange { from: 20, to: 24 },
        ]
    );
}

#[test]
fn save_layout_crc32_covers_padded_struct_and_recomputes_on_write()
{
    let text = r#"
[[format]]
id = "crc"
match = { name_glob = "*.crc", size = 10 }
struct_size = 12
endian = "little"

[format.checksum]
algorithm = "crc32"
reflected = true
polynomial = 0xEDB88320
init = 0
xor_out = 0
store = { at = 0, type = "u32" }
covers = { from = 4, to = "struct_end" }

[[format.field]]
path = "payload"
at = 4
type = "bytes"
length = 6
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("save.crc", 10).expect("format matches");
    let mut bytes = vec![0, 0, 0, 0, b'1', b'2', b'3', b'4', b'5', b'6'];

    let before = save_format.interpret(&bytes).expect("interpret");
    let checksum = before.checksum.as_ref().expect("checksum");
    assert_eq!(checksum.algorithm, "crc32");
    assert_eq!(checksum.covers.from, 4);
    assert_eq!(checksum.covers.to, 12);
    assert_eq!(checksum.store.from, 0);
    assert_eq!(checksum.store.to, 4);
    assert_eq!(checksum.stored, 0);
    assert_eq!(checksum.recomputed, 0x47C7_1D6C);
    assert!(!checksum.verified);

    let written = save_format.write_checksum(&mut bytes).expect("write checksum");
    assert_eq!(written, 0x47C7_1D6C);
    assert_eq!(bytes.get(..4), Some([0x6C, 0x1D, 0xC7, 0x47].as_slice()));

    let after = save_format.interpret(&bytes).expect("interpret after write");
    assert!(before.doubt().is_some() && after.doubt().is_none());
    let checksum = after.checksum.as_ref().expect("checksum");
    assert_eq!(checksum.stored, 0x47C7_1D6C);
    assert_eq!(checksum.recomputed, 0x47C7_1D6C);
    assert!(checksum.verified);
}

#[test]
fn save_layout_sum32_resolves_anchors_from_end_and_big_endian_store()
{
    let text = r#"
[[format]]
id = "sum"
match = { size = 16 }
endian = "big"

[[format.anchor]]
id = "frame"
marker = "MARK"
position = "after"

[[format.field]]
path = "marked"
at = { anchor = "frame", index = 1, plus = 1 }
type = "u8"

[[format.field]]
path = "trailer"
at = { from_end = 4 }
type = "u32"

[format.checksum]
algorithm = "sum32"
store = { at = { from_end = 4 }, type = "u32" }
covers = { from = 0, to = "store" }
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("save.sum", 16).expect("format matches");
    let bytes = vec![
        b'M', b'A', b'R', b'K', 0x01, 0x02,
        b'M', b'A', b'R', b'K', 0x00, 0x07,
        0, 0, 0, 0,
    ];

    let before = save_format.interpret(&bytes).expect("interpret");
    assert_eq!(field_by_path(&before, "marked").value, serde_json::json!(7));
    assert_eq!(field_by_path(&before, "trailer").value, serde_json::json!(0));
    assert_eq!(before.anchors.len(), 2);
    assert_eq!(before.anchors.get(1).expect("second anchor").offset, 10);
    let checksum = before.checksum.as_ref().expect("checksum");
    assert_eq!(checksum.algorithm, "sum32");
    assert_eq!(checksum.covers.from, 0);
    assert_eq!(checksum.covers.to, 12);
    assert_eq!(checksum.recomputed, 0x260);
    assert!(!checksum.verified);

    let mut writable = bytes.clone();
    let written = save_format.write_checksum(&mut writable).expect("write checksum");
    assert_eq!(written, 0x260);
    assert_eq!(writable.get(12..16), Some([0x00, 0x00, 0x02, 0x60].as_slice()));
    let after = save_format.interpret(&writable).expect("interpret after write");
    assert!(after.checksum.as_ref().expect("checksum").verified);

    let mut cut = bytes;
    cut.truncate(6);
    cut.resize(16, 0);
    let told = save_format.interpret(&cut).expect_err("one frame is missing").to_string();
    assert!(told.contains("needs the part `frame` number 2, and the file has 1 of them, so it was cut off or is damaged"), "{told}");
}

#[test]
fn save_layout_refuses_unknown_keys_and_overlapping_element_fields()
{
    let top_level = r#"
mystery = true

[[format]]
id = "demo"
match = { size = 4 }
endian = "little"
"#;
    assert!(parse_error_message(top_level).contains("mystery"));

    let format_level = r#"
[[format]]
id = "demo"
match = { size = 4 }
endian = "little"
mystery = 1
"#;
    assert!(parse_error_message(format_level).contains("mystery"));

    let field_level = r#"
[[format]]
id = "demo"
match = { size = 4 }
endian = "little"

[[format.field]]
path = "x"
at = 0
type = "u8"
mystery = 1
"#;
    assert!(parse_error_message(field_level).contains("mystery"));

    let checksum_level = r#"
[[format]]
id = "demo"
match = { size = 4 }
endian = "little"

[format.checksum]
algorithm = "sum32"
store = { at = 0, type = "u32" }
covers = { from = 0, to = "store" }
mystery = 1
"#;
    assert!(parse_error_message(checksum_level).contains("mystery"));

    let overlap = r#"
[[format]]
id = "overlap"
match = { size = 4 }
endian = "little"

[[format.array]]
path = "items"
at = 0
count = 1
stride = 4
element = { fields = [ { path = "a", at = 0, type = "u16" }, { path = "b", at = 1, type = "u8" } ] }
"#;
    let message = parse_error_message(overlap);
    assert!(message.contains("overlap"), "{message}");
}

#[test]
fn save_layout_resolves_additive_terms_and_field_divisor_counts()
{
    let text = r#"
[[format]]
id = "dynamic"
match = { size = 48 }
endian = "little"

[[format.anchor]]
id = "block"
marker = "BLK"
position = "after"

[[format.field]]
path = "len.bytes"
at = 24
type = "u32"

[[format.field]]
path = "first"
at = { anchor = "block", index = 0, plus = 4 }
type = "u16"

[[format.field]]
path = "second"
at = { anchor = "block", index = 0, plus = 6, add = [ { field = "first", mul = 2 } ] }
type = "u16"

[[format.array]]
path = "pair"
at = { anchor = "block", index = 0, plus = 0x20, add = [ { field = "first", mul = 1 } ] }
count = { field = "second" }
stride = 1
element = { type = "u8" }

[[format.array]]
path = "words"
at = 28
count = { field = "len.bytes", divisor = 4 }
stride = 4
element = { type = "u32" }
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("save.dynamic", 48).expect("format matches");
    let mut bytes = vec![0u8; 48];
    write_test_bytes(&mut bytes, 0, b"BLK");
    write_test_bytes(&mut bytes, 24, &8u32.to_le_bytes());
    write_test_bytes(&mut bytes, 7, &3u16.to_le_bytes());
    let second_offset = 3usize + 6 + 3 * 2;
    write_test_bytes(&mut bytes, second_offset, &4u16.to_le_bytes());
    let pair_offset = 3usize + 0x20 + 3;
    write_test_bytes(&mut bytes, pair_offset, &[1, 2, 3, 4]);
    write_test_bytes(&mut bytes, 28, &7u32.to_le_bytes());
    write_test_bytes(&mut bytes, 32, &9u32.to_le_bytes());

    let annotated = save_format.interpret(&bytes).expect("interpret dynamic layout");
    assert_eq!(field_by_path(&annotated, "second").value, serde_json::json!(4));
    let pair = annotated
        .arrays
        .iter()
        .find(|array| array.path == "pair")
        .expect("pair array");
    assert_eq!(pair.offset, pair_offset);
    assert_eq!(pair.count, 4);
    let words = annotated
        .arrays
        .iter()
        .find(|array| array.path == "words")
        .expect("words array");
    assert_eq!(words.offset, 28);
    assert_eq!(words.count, 2);
    assert_eq!(field_by_path(&annotated, "pair[3]").value, serde_json::json!(4));
    assert_eq!(field_by_path(&annotated, "words[1]").value, serde_json::json!(9));
}

#[test]
fn save_layout_counts_until_next_anchor_span()
{
    let text = r#"
[[format]]
id = "span"
match = { size = 27 }
endian = "little"

[[format.anchor]]
id = "block"
marker = "BLK"
position = "after"

[[format.array]]
path = "items"
at = { anchor = "block", index = 0, plus = 4 }
count = { until_next = true, trailing = 1, divisor = 2 }
stride = 2
element = { fields = [ { path = "low", at = 0, type = "u8" }, { path = "high", at = 1, type = "u8" } ] }
"#;
    let layout = parse_layout(text);
    let save_format = layout.match_file("save.span", 27).expect("format matches");
    let mut bytes = vec![0u8; 27];
    write_test_bytes(&mut bytes, 0, b"BLK");
    for index in 0..8usize
    {
        let offset = 7usize + index * 2;
        write_test_bytes(&mut bytes, offset, &[u8::try_from(index).expect("index fits u8"), 0x10]);
    }
    write_test_bytes(&mut bytes, 23, &[0xFF]);
    write_test_bytes(&mut bytes, 24, b"BLK");

    let annotated = save_format.interpret(&bytes).expect("interpret span layout");
    let items = annotated
        .arrays
        .iter()
        .find(|array| array.path == "items")
        .expect("items array");
    assert_eq!(items.offset, 7);
    assert_eq!(items.count, 8);
    assert_eq!(field_by_path(&annotated, "items[7].low").value, serde_json::json!(7));
    assert_eq!(field_by_path(&annotated, "items[7].high").value, serde_json::json!(16));

    let empty = save_format.interpret(&[0u8; 27]).expect_err("nothing marks a block").to_string();
    assert!(empty.contains("nothing in the file is marked `BLK` as the part `block` is, so it was cut off or is damaged"), "{empty}");
}

#[test]
fn a_part_that_a_save_need_not_have_takes_only_its_own_fields_along()
{
    let layout = parse_layout(
        r#"
[[format]]
id = "scripts"
match = { size = 16 }
endian = "little"

[[format.anchor]]
id = "job"
marker = "JOB\u0000"
position = "before"
optional = true

[[format.field]]
path = "money"
at = 0
type = "u8"

[[format.field]]
path = "job.step"
at = { anchor = "job", index = 1, plus = 4 }
type = "u8"

[[format.array]]
path = "job.order"
at = { anchor = "job", index = 1, plus = 5 }
count = 2
element = { type = "u8" }
"#,
    );
    let read = |bytes: &[u8]| {
        let format = layout.match_file("save", 16).expect("format matches");
        let read = format.interpret(bytes).expect("a save with or without the job");
        return read.fields.iter().map(|field| return format!("{} {}", field.path, field.value)).collect::<Vec<_>>();
    };
    let mut bytes = vec![7u8; 16];
    assert_eq!(read(&bytes), ["money 7"]);
    write_test_bytes(&mut bytes, 2, b"JOB\0");
    assert_eq!(read(&bytes), ["money 7"], "the first is another list with that name");
    write_test_bytes(&mut bytes, 7, b"JOB\0\x03\x01\x00");
    assert_eq!(read(&bytes), ["money 7", "job.step 3", "job.order[0] 1", "job.order[1] 0"]);
}


fn write_test_bytes(bytes: &mut [u8], offset: usize, data: &[u8])
{
    let end = offset.checked_add(data.len()).expect("range end fits");
    bytes
        .get_mut(offset..end)
        .expect("test buffer range")
        .copy_from_slice(data);
}

#[test]
fn save_layout_refuses_add_terms_with_unknown_non_integer_or_forward_fields()
{
    let header = r#"
[[format]]
id = "bad"
match = { size = 8 }
endian = "little"

[[format.anchor]]
id = "block"
marker = "BLK"
position = "after"
"#;
    let unknown = format!(
        "{header}\n[[format.field]]\npath = \"a\"\nat = {{ anchor = \"block\", index = 0, plus = 4, add = [ {{ field = \"missing\" }} ] }}\ntype = \"u32\"\n"
    );
    assert!(parse_error_message(&unknown).contains("unknown field"));

    let non_integer = format!(
        "{header}\n[[format.field]]\npath = \"f\"\nat = 0\ntype = \"f32\"\n\n[[format.field]]\npath = \"a\"\nat = {{ anchor = \"block\", index = 0, plus = 4, add = [ {{ field = \"f\" }} ] }}\ntype = \"u32\"\n"
    );
    assert!(parse_error_message(&non_integer).contains("non-integer"));

    let forward = format!(
        "{header}\n[[format.field]]\npath = \"a\"\nat = {{ anchor = \"block\", index = 0, plus = 4, add = [ {{ field = \"b\" }} ] }}\ntype = \"u32\"\n\n[[format.field]]\npath = \"b\"\nat = 0\ntype = \"u32\"\n"
    );
    assert!(parse_error_message(&forward).contains("not resolved before"));

    let self_reference = format!(
        "{header}\n[[format.field]]\npath = \"a\"\nat = {{ anchor = \"block\", index = 0, plus = 4, add = [ {{ field = \"a\" }} ] }}\ntype = \"u32\"\n"
    );
    assert!(parse_error_message(&self_reference).contains("not resolved before"));
}

#[test]
fn save_layout_refuses_edits_in_a_format_that_is_decoded_first()
{
    let text = "[[format]]\nid = \"locked\"\nmatch = { name_glob = \"*.locked\" }\ndecode = \"demo.save\"\nendian = \"little\"\n\n[[format.field]]\npath = \"cash\"\nat = 0\ntype = \"u32\"\nedit = { min = 0 }\n";
    let message = parse_error_message(text);
    assert!(message.contains("`encode`"), "{message}");
}

#[test]
fn save_layout_takes_edits_in_a_decoded_format_that_can_be_encoded_again()
{
    let format = |keys: &str, edit: &str| {
        return format!(
            "[[format]]\nid = \"locked\"\nmatch = {{ name_glob = \"*.locked\" }}\n{keys}endian = \"little\"\n\n\
             [[format.field]]\npath = \"cash\"\nat = 0x0\ntype = \"u32\"\ncategory = \"player\"\n\
             description = \"Cash.\"\nconfidence = \"verified\"\nsource = \"test\"\n{edit}"
        );
    };
    let edit = "edit = { min = 0, max = 10 }\n";
    let both = "decode = \"demo.save\"\nencode = \"demo.save\"\n";
    parse_save_layout(&format(both, edit)).expect("the codec encodes what was edited");
    for (keys, reason) in [
        ("encode = \"demo.save\"\n", "needs `decode`"),
        ("decode = \"demo.save\"\nencode = \" \"\n", "`encode` codec id is empty"),
    ]
    {
        let error = parse_save_layout(&format(keys, "")).expect_err("refused").to_string();
        assert!(error.contains(reason), "{reason}: {error}");
    }
}

#[test]
fn save_layout_refuses_duplicate_field_paths()
{
    let text = "[[format]]\nid = \"dup\"\nmatch = { name_glob = \"*.dup\" }\nendian = \"little\"\n\n[[format.field]]\npath = \"same\"\nat = 0\ntype = \"u8\"\n\n[[format.field]]\npath = \"same\"\nat = 1\ntype = \"u8\"\n";
    let message = parse_error_message(text);
    assert!(message.contains("declared twice"), "{message}");
}

#[test]
fn save_layout_refuses_duplicate_format_match_rules()
{
    let text = "[[format]]\nid = \"first\"\nmatch = { name_glob = \"*.dup\" }\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n\n[[format]]\nid = \"second\"\nmatch = { name_glob = \"*.DUP\" }\nendian = \"little\"\n\n[[format.field]]\npath = \"b\"\nat = 0\ntype = \"u8\"\n";
    let message = parse_error_message(text);
    assert!(message.contains("same match rule"), "{message}");
}

#[test]
fn save_layout_format_route_defaults_to_false_and_reads_true()
{
    let defaulted = parse_layout("[[format]]\nid = \"default\"\nmatch = { size = 1 }\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n");
    let defaulted_format = defaulted.match_file("save.bin", 1).expect("format matches");
    assert!(!defaulted_format.is_routed());

    let routed = parse_layout("[[format]]\nid = \"routed\"\nmatch = { size = 1 }\nroute = true\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n");
    let routed_format = routed.match_file("save.bin", 1).expect("format matches");
    assert!(routed_format.is_routed());
}

/// Two games in one format: `game` is 1 or 2, and only game 1 has the table.
const SHARED_FORMAT: &str = "[[format]]\nid = \"shared\"\nmatch = { name_glob = \"*.sav\" }\nendian = \"little\"\n\n[[format.field]]\npath = \"game\"\nat = 0\ntype = \"u8\"\n\n[[format.field]]\npath = \"first.score\"\nwhen = { field = \"game\", equals = 1 }\nat = 1\ntype = \"u8\"\n\n[[format.field]]\npath = \"second.score\"\nwhen = { field = \"game\", equals = 2 }\nat = 1\ntype = \"u8\"\n\n[[format.array]]\npath = \"first.table\"\nwhen = { field = \"game\", equals = 1 }\nat = 2\ncount = 4\nstride = 1\nelement = { type = \"u8\" }\n";

#[test]
fn save_layout_reads_only_the_parts_the_saves_own_game_has()
{
    let layout = parse_layout(SHARED_FORMAT);
    let format = layout.match_file("slot.sav", 6).expect("format matches");
    let paths = |bytes: &[u8]| -> Vec<String> {
        let annotated = format.interpret(bytes).expect("the save reads");
        return annotated.fields.iter().map(|field| return field.path.clone()).collect();
    };

    let first = paths(&[1, 7, 0, 0, 0, 0]);
    assert!(first.contains(&"first.score".to_string()), "{first:?}");
    assert!(first.contains(&"first.table[3]".to_string()), "{first:?}");
    assert!(!first.contains(&"second.score".to_string()), "{first:?}");

    // The other game's save is too short for the table, and reads all the same.
    assert_eq!(paths(&[2, 7]), ["game", "second.score"]);
}

/// A friend whose liking is always there, and may be changed once `met` is 1.
const FRIEND_FORMAT: &str = "[[format]]\nid = \"friend\"\nmatch = { size = 2 }\nendian = \"little\"\n\n[[format.field]]\npath = \"met\"\nat = 0\ntype = \"u8\"\n\n[[format.field]]\npath = \"liking\"\nat = 1\ntype = \"u8\"\nconfidence = \"verified\"\nedit = { max = 100, when = { field = \"met\", equals = 1 } }\n";

#[test]
fn a_field_is_read_in_a_save_that_does_not_take_an_edit_of_it()
{
    let layout = parse_layout(FRIEND_FORMAT);
    let format = layout.match_file("save", 2).expect("format matches");
    let liking = |met: u8| {
        let annotated = format.interpret(&[met, 50]).expect("the save reads");
        let field = annotated.fields.into_iter().find(|field| return field.path == "liking").expect("it is always there");
        return (field.shown(), field.is_editable(), field.closed_by);
    };

    assert_eq!(liking(1), ("50".to_string(), true, None));
    assert_eq!(liking(0), ("50".to_string(), false, Some("met".to_string())));
}

#[test]
fn an_edit_may_wait_until_a_field_holds_enough()
{
    let layout = parse_layout(&FRIEND_FORMAT.replace("equals = 1", "at_least = 4"));
    let format = layout.match_file("save", 2).expect("format matches");
    let is_open = |met: u8| {
        let annotated = format.interpret(&[met, 50]).expect("the save reads");
        return annotated.fields.iter().any(|field| return field.path == "liking" && field.is_editable());
    };
    assert_eq!([0, 3, 4, 200].map(is_open), [false, false, true, true]);

    for neither_or_both in ["", ", equals = 1, at_least = 4"]
    {
        let error = parse_error_message(&FRIEND_FORMAT.replace(", equals = 1", neither_or_both));
        assert!(error.contains("needs either `equals` or `at_least`"), "{error}");
    }
}

#[test]
fn an_edit_may_only_wait_for_a_field_that_stands_before_it()
{
    let unknown = FRIEND_FORMAT.replace("field = \"met\"", "field = \"gone\"");
    assert!(parse_error_message(&unknown).contains("unknown field `gone`"));

    let itself = FRIEND_FORMAT.replace("field = \"met\"", "field = \"liking\"");
    assert!(parse_error_message(&itself).contains("not resolved before"));

    let in_array = format!(
        "{FRIEND_FORMAT}\n[[format.array]]\npath = \"all\"\nat = 0\ncount = 2\nstride = 1\nelement = {{ type = \"u8\", confidence = \"verified\", edit = {{ max = 9, when = {{ field = \"met\", equals = 1 }} }} }}\n"
    );
    assert!(parse_error_message(&in_array).contains("only outside of an array"));
}

#[test]
fn save_layout_refuses_a_condition_on_a_field_it_cannot_know_yet()
{
    let unknown = SHARED_FORMAT.replace("when = { field = \"game\"", "when = { field = \"gone\"");
    assert!(parse_error_message(&unknown).contains("unknown field `gone`"));

    let later = SHARED_FORMAT.replacen(
        "at = 0\ntype = \"u8\"\n",
        "when = { field = \"second.score\", equals = 1 }\nat = 0\ntype = \"u8\"\n",
        1,
    );
    assert!(parse_error_message(&later).contains("not resolved before"));
}

/// A codec can check the save itself and tell both sums.
#[test]
fn a_save_whose_two_sums_differ_is_doubted()
{
    let text = r#"
[[format]]
id = "sums"
match = { size = 2 }
endian = "little"
whole_when_same = ["stored", "computed"]
field = [{ path = "stored", at = 0, type = "u8" }, { path = "computed", at = 1, type = "u8" }]
"#;
    let layout = parse_layout(text);
    let doubted = |bytes: [u8; 2]| return layout.match_file("save", 2).expect("it matches").interpret(&bytes).expect("it reads").doubt().is_some();
    assert_eq!([[7, 7], [7, 8]].map(doubted), [false, true]);
    let refused = parse_save_layout(&text.replace("\"computed\"]", "\"other\"]")).expect_err("there is no such field").to_string();
    assert!(refused.contains("whole_when_same names `other`"), "{refused}");
}

/// Only a codec writes something along with a change, and the package says what.
#[test]
fn what_a_codec_writes_along_is_named_by_the_package()
{
    let text = r#"
[[format]]
id = "coded"
match = { size = 2 }
endian = "little"
route = true
decode = "game.save"
encode = "game.save"
written_along = ["header.title", "list*.done"]
field = [{ path = "header.title", at = 0, type = "u8" }]
"#;
    let read = parse_layout(text).match_file("save", 2).expect("it matches").interpret(&[1, 2]).expect("it reads");
    assert!(read.has_codec_writing_along());
    let along = ["header.title", "list[3].done", "list[3].label", "money"].map(|path| return read.is_written_along(path));
    assert_eq!(along, [true, true, false, false]);
    let refused = |from: &str, to: &str| return parse_save_layout(&text.replace(from, to)).expect_err("refused").to_string();
    assert!(refused("encode = \"game.save\"\n", "").contains("`written_along` needs `encode`"));
    let of_module = text.replace("encode = \"game.save\"\n", "").replace("route = true\n", "");
    let read = parse_layout(&of_module).match_file("save", 2).expect("it matches").interpret(&[1, 2]).expect("it reads");
    assert!(read.is_written_along("header.title"), "a module of the package edits the save");
    assert!(!read.has_codec_writing_along(), "and only what it names is left to it");
    assert!(refused("\"header.title\", \"list", "\"*\", \"list").contains("a pattern without a name"));
}

/// A save that was cut off has lost the sum that stands at its end.
#[test]
fn a_save_without_its_sums_is_doubted()
{
    let layout = parse_layout(
        r#"
[[format]]
id = "sums"
match = { name_glob = "save" }
endian = "little"
whole_when_same = ["stored", "computed"]
field = [
    { path = "has_sums", at = 0, type = "u8" },
    { path = "stored", at = 1, type = "u8", when = { field = "has_sums", equals = 1 } },
    { path = "computed", at = 2, type = "u8", when = { field = "has_sums", equals = 1 } },
]
"#,
    );
    let doubted = |bytes: [u8; 3]| return layout.match_file("save", 3).expect("it matches").interpret(&bytes).expect("it reads").doubt().is_some();
    assert_eq!([[1, 7, 7], [1, 7, 8], [0, 7, 7]].map(doubted), [false, true, true]);
}

/// A plain sum of the bytes does not miss zeros that are gone; the length does.
#[test]
fn a_save_of_another_length_than_it_says_is_doubted()
{
    let text = r#"
[[format]]
id = "sized"
match = { name_glob = "save" }
endian = "little"
size_in = "size"
field = [{ path = "size", at = 0, type = "u8" }]
"#;
    let layout = parse_layout(text);
    let doubted = |bytes: &[u8]| return layout.match_file("save", bytes.len() as u64).expect("it matches").interpret(bytes).expect("it reads").doubt().is_some();
    assert_eq!([&[4, 0, 0, 0][..], &[4, 0, 0], &[4, 0, 0, 0, 0]].map(doubted), [false, true, true]);
    let refused = parse_save_layout(&text.replace("size_in = \"size\"", "size_in = \"length\"")).expect_err("there is no such field").to_string();
    assert!(refused.contains("size_in names `length`"), "{refused}");
}

#[test]
fn a_copy_of_a_save_is_known_by_the_name_the_game_gave_it()
{
    let format = |id: &str, rule: &str| {
        return format!("[[format]]\nid = \"{id}\"\nmatch = {{ {rule} }}\nendian = \"little\"\n\n[[format.field]]\npath = \"a\"\nat = 0\ntype = \"u8\"\n\n");
    };
    let text = [format("slot", "name_glob = \"SLOT4??\""), format("whole", "name_glob = \"*.sav\", size = 16"), format("profile", "name_glob = \"my_profile.dat\"")].concat();
    let layout = parse_save_layout(&text).expect("the layout parses");
    let known = |name: &str, size: u64| return layout.match_file(name, size).map(SaveFormat::id);
    for name in ["SLOT412", "SLOT412.bak", "slot412 (2)", "SLOT412 - Copy", "before the heist SLOT412", "cash__SLOT412", "\u{c9}t\u{e9} SLOT412.old"]
    {
        assert_eq!(known(name, 9), Some("slot"), "{name}");
    }
    assert_eq!((known("one.sav.bak", 16), known("one.sav.bak", 17)), (Some("whole"), None), "a copy has the size of a save too");
    assert_eq!(known("my_profile.dat.bak", 5), Some("profile"), "a name with a gap in it");
    for name in ["SLOT4123", "XSLOT412", "SLOT41", "one.savegame", "", "..."]
    {
        assert_eq!(known(name, 16), None, "{name}");
    }
    assert_eq!(known("SLOT412.sav", 16), Some("whole"), "its own name comes before one within it");
    assert_eq!(layout.size_by_name("one.sav.bak", 9), Some(16), "a copy that was cut off");
}

/// A number that stands for a thing is one of those, and nothing is a hole between them.
#[test]
fn a_field_takes_only_the_numbers_it_names()
{
    let text = r#"
[[format]]
id = "slots"
match = { size = 4 }
endian = "little"
route = true
field = [
    { path = "handgun", at = 0, type = "u16", confidence = "verified", edit = { one_of = [0, 7, 9] } },
    { path = "rounds", at = 2, type = "u16", confidence = "verified", edit = { min = 0, max = 1500 } },
]

[[format.preset]]
id = "weapons"
name = "A weapon"
description = "Into an empty slot."
set = [{ field = "handgun", at_least = 7 }, { field = "rounds", at_least = 1500 }]
"#;
    let layout = parse_layout(text);
    let format = layout.match_file("save", 4).expect("it matches");
    let written = |to: &str| {
        let save = format.interpret(&[7, 0, 5, 0]).expect("it reads");
        let handgun = save.fields.first().expect("the handgun");
        return encode_field_value(handgun, handgun.edit.as_ref().expect("it can be changed"), save.endian, to, &[7, 0]);
    };
    assert_eq!(written("9").expect("a weapon"), [9, 0]);
    let error = written("8").expect_err("a hole").to_string();
    assert!(error.contains("takes one of 0, 7, 9, and not 8"), "{error}");
    let given = |bytes: [u8; 4]| {
        let save = format.interpret(&bytes).expect("it reads");
        let fitted = format.presets_for(&save).expect("the presets");
        let changes = fitted.iter().flat_map(|preset| return preset.changes(|_| return None));
        return changes.map(|change| return format!("{} {}", change.address, change.value.unwrap_or("stays"))).collect::<Vec<_>>();
    };
    assert_eq!(given([0, 0, 0, 0]), ["handgun 7", "rounds 1500"], "an empty slot is filled");
    assert!(!given([9, 0, 0, 0]).contains(&"handgun 7".to_string()), "a weapon in hand stays");
    let refused = |from: &str, to: &str| return parse_save_layout(&text.replace(from, to)).expect_err("refused").to_string();
    assert!(refused("one_of = [0, 7, 9]", "min = 0, one_of = [0, 7, 9]").contains("`one_of` in place of them"));
}
