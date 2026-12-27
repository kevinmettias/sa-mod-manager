//! Tests that a legacy code-page preset reads and re-encodes byte for byte.

use crate::prelude::FixtureValue;
use crate::prelude::fs;
use crate::prelude::TextEncoding;
use super::*;

#[test]
fn a_legacy_code_page_preset_reads_and_reencodes_unchanged()
{
    use crate::parsing::encode_text_strict;
    let dir = std::env::temp_dir().join(format!(
        "sa-mod-manager-preset-encoding-{}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).fixture("create fixture");
    let path = dir.join("enbseries.ini");
    let mut bytes = b"[GENERAL]\r\nName=Animac".to_vec();
    bytes.extend_from_slice(&SAMPLE_ENCODED_BYTES);
    bytes.extend_from_slice(b"o\r\nKey=1\r\n");
    fs::write(&path, &bytes).fixture("write fixture");
    let document = read_preset_document(&path).fixture("read legacy preset");
    assert_eq!(document.encoding, TextEncoding::Windows1252);
    assert!(document.text.contains("Animacção"), "{}", document.text);
    assert!(
        document.text.contains("\r\n"),
        "line endings survive decoding"
    );
    assert_eq!(
        encode_text_strict(&document.text, document.encoding).fixture("representable"),
        bytes,
        "re-encoding reproduces the original bytes"
    );
    fs::remove_dir_all(&dir).fixture("remove fixture");
}
