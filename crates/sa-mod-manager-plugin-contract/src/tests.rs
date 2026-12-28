use super::*;
use std::collections::BTreeSet;

#[test]
fn every_operation_has_one_id_that_reads_back()
{
    let mut ids = BTreeSet::new();
    for operation in PluginOperation::ALL
    {
        assert!(ids.insert(operation.id()), "{operation} is there twice");
        assert_eq!(PluginOperation::from_id(operation.id()), Some(operation));
    }
    for operation in CodecOperation::ALL
    {
        assert!(ids.insert(operation.id()), "{operation} is there twice");
        assert_eq!(CodecOperation::from_id(operation.id()), Some(operation));
    }
}

#[test]
fn a_host_accepts_what_was_written_for_it_or_for_an_older_minor_version()
{
    let version = |text: &str| return ContractVersion::parse(text).expect("a version");
    let host = version("1.2");
    for (stated, accepted) in [
        ("1.2", true),
        ("1.0", true),
        ("1.2-draft", true),
        ("1.3", false),
        ("1.3-draft", false),
        ("2.0", false),
        ("0.9", false),
    ]
    {
        assert_eq!(host.accepts(version(stated)), accepted, "{stated}");
        assert_eq!(host.check(stated).is_ok(), accepted, "{stated}");
    }
    assert_eq!(
        host.check("2.0"),
        Err("contract `2.0` is not supported (host contract is `1.2`)".to_string())
    );
    assert!(host.check("latest").is_err());
    assert!(host.reads(version("1.3")), "data for a later minor version is read without what it added");
    assert!(!host.reads(version("2.0")));
    assert!(!version("1.0-draft").accepts(version("1.0")), "a release is newer than its draft");
}

#[test]
fn a_range_and_bytes_read_back_as_they_were()
{
    for range in [(0, 0), (7, 12), (u32::MAX, 1), (1, u32::MAX)]
    {
        assert_eq!(unpack_range(pack_range(range.0, range.1)), range);
    }
    let bytes: Vec<u8> = (0..=u8::MAX).collect();
    assert_eq!(decode_hex(&encode_hex(&bytes)), Ok(bytes));
    assert_eq!(encode_hex(&[0x0f, 0xa0]), "0fa0");
    assert_eq!(decode_hex("0FA0"), Ok(vec![0x0f, 0xa0]));
    assert!(decode_hex("0f0").is_err());
    assert!(decode_hex("zz").is_err());
}
