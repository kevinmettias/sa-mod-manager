//! Parity between the Rust GTA SA save reader and the package-data save layout.

use crate::capabilities::parse_save_layout;
use crate::capabilities::save_layout::AnnotatedLayout;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::prelude::*;
use super::{FieldKind, PluginSave, SaveCodec, enumerate, resolve};

fn interpret_with_package(bytes: &[u8]) -> AnnotatedLayout
{
    let path = crate::test_support::repository_root()
        .join("packages")
        .join("gta-sa")
        .join("save-layout.toml");
    let text = fs::read_to_string(&path).expect("read the package save layout");
    let layout = parse_save_layout(&text).expect("parse the package save layout");
    let size = u64::try_from(bytes.len()).expect("save size fits u64");
    let save_format = layout.match_file("GTASAsf1.b", size).expect("format matches");
    return save_format.interpret(bytes).expect("interpret the save");
}

fn kind_name(kind: FieldKind) -> &'static str
{
    return match kind
    {
        FieldKind::U8 => "u8",
        FieldKind::U16 => "u16",
        FieldKind::U32 => "u32",
        FieldKind::I32 => "i32",
        FieldKind::F32 => "f32",
        FieldKind::Bool => "bool8",
        FieldKind::Text => "ascii",
        FieldKind::Bits(..) => "bits",
    };
}

fn value_matches(value: &serde_json::Value, kind: FieldKind, expected: &str) -> bool
{
    return match kind
    {
        FieldKind::U8 | FieldKind::U16 | FieldKind::U32 | FieldKind::I32 | FieldKind::Bits(..) =>
        {
            let Ok(expected_integer) = expected.parse::<i64>() else
            {
                return false;
            };
            value.as_i64() == Some(expected_integer)
        }
        FieldKind::Bool => value.as_bool() == Some(expected == "true"),
        FieldKind::F32 =>
        {
            let Ok(expected_number) = expected.parse::<f32>() else
            {
                return false;
            };
            match value.as_f64()
            {
                Some(number) =>
                {
                    number.total_cmp(&f64::from(expected_number)) == std::cmp::Ordering::Equal
                }
                None => false,
            }
        }
        FieldKind::Text => value.as_str().is_some_and(|text| text.trim() == expected),
    };
}

fn compare_reader_with_layout(save: &PluginSave, annotated: &AnnotatedLayout) -> Vec<String>
{
    let mut by_position: BTreeMap<(usize, &'static str), &AnnotatedField> = BTreeMap::new();
    for field in &annotated.fields
    {
        by_position
            .entry((field.offset, field.kind.name()))
            .or_insert(field);
    }
    let mut failures = Vec::new();
    for entry in enumerate(save).expect("list the fields")
    {
        let Ok(resolved) = resolve(save, &entry.address) else
        {
            failures.push(format!("{}: the oracle did not resolve its own address", entry.address));
            continue;
        };
        let expected_kind = kind_name(resolved.kind);
        let Some(data_field) = by_position.get(&(resolved.offset, expected_kind)) else
        {
            failures.push(format!(
                "{}: no data field at {:#x} with type {}",
                entry.address,
                resolved.offset,
                kind_name(resolved.kind)
            ));
            continue;
        };
        if resolved.kind == FieldKind::Text && data_field.length != resolved.text_len
        {
            failures.push(format!(
                "{}: data length {} differs from reader text length {}",
                entry.address, data_field.length, resolved.text_len
            ));
            continue;
        }
        if !value_matches(&data_field.value, resolved.kind, &entry.value)
        {
            failures.push(format!(
                "{}: data value {} differs from reader value `{}`",
                entry.address, data_field.value, entry.value
            ));
        }
    }
    return failures;
}

fn verify_checksum_report(annotated: &AnnotatedLayout)
{
    let checksum = annotated.checksum.as_ref().expect("the layout records a checksum");
    assert_eq!(checksum.algorithm, "sum32");
    assert_eq!(checksum.covers.from, 0);
    assert_eq!(checksum.covers.to, 0x317FC);
    assert_eq!(checksum.store.from, 0x317FC);
    assert_eq!(checksum.store.to, 0x31800);
    assert!(checksum.verified, "the stored checksum is recomputed and matches");
}

fn loaded_codec() -> SaveCodec
{
    let packages = crate::capabilities::package_store::platform_packages().expect("read the packages");
    let (_, codec) = SaveCodec::of_packages(&packages).pop().expect("a package with a save codec");
    return codec;
}

#[test]
fn sa_layout_parity_matches_the_rust_reader_on_the_synthetic_sample()
{
    let bytes = super::sample_save_for_editing();
    let annotated = interpret_with_package(&bytes);
    let codec = loaded_codec();
    let save = PluginSave::parse(codec, bytes).expect("parse the synthetic sample save");
    let address_count = enumerate(&save).expect("list the fields").len();
    assert!(address_count > 1000, "reader enumerated {address_count} addresses");

    let failures = compare_reader_with_layout(&save, &annotated);
    assert!(
        failures.is_empty(),
        "{} parity failure(s):\n{}",
        failures.len(),
        failures.iter().take(20).cloned().collect::<Vec<String>>().join("\n")
    );
    verify_checksum_report(&annotated);
}

#[test]
fn sa_layout_parity_matches_real_saves_when_requested()
{
    let Some(folder) = env::var_os("SA_MOD_MANAGER_REAL_SA_SAVES").filter(|value| !value.is_empty())
    else
    {
        eprintln!("layout_parity: skipped (SA_MOD_MANAGER_REAL_SA_SAVES is not set)");
        return;
    };
    let directory = PathBuf::from(folder);
    let entries = fs::read_dir(&directory).expect("read the real saves folder");
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    let codec = loaded_codec();
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for path in paths
    {
        let bytes = fs::read(&path).expect("read a real save");
        let Ok(save) = PluginSave::parse(codec.clone(), bytes.clone()) else
        {
            eprintln!("layout_parity: skipped {} (not a GTA SA PC save)", path.display());
            continue;
        };
        checked = checked.saturating_add(1);
        let annotated = interpret_with_package(&bytes);
        verify_checksum_report(&annotated);
        for failure in compare_reader_with_layout(&save, &annotated)
        {
            failures.push(format!("{}: {failure}", path.display()));
        }
    }
    assert!(checked > 0, "no GTA SA save was checked in {}", directory.display());
    assert!(
        failures.is_empty(),
        "{} parity failure(s):\n{}",
        failures.len(),
        failures.iter().take(20).cloned().collect::<Vec<String>>().join("\n")
    );
    println!("layout_parity: checked {checked} real save(s) in {}", directory.display());
}
