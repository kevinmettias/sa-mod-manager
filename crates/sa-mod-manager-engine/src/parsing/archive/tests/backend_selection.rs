//! Tests that .wrap packages use the native zip reader and unsupported compression routes to 7-Zip.

use crate::prelude::FixtureValue;
use super::super::{ArchiveBackend, archive_backend, list_archive_entries_native};
use crate::prelude::*;
use super::*;

pub(super) const SAMPLE_ZIP_METHOD: u16 = 9;

pub(super) const ZIP_LOCAL_HEADER_SIGNATURE: u32 = 0x0403_4b50;

pub(super) const ZIP_CENTRAL_HEADER_SIGNATURE: u32 = 0x0201_4b50;

pub(super) const ZIP_END_SIGNATURE: u32 = 0x0605_4b50;

pub(super) const ZIP_VERSION: u16 = 20;

#[test]
fn wrap_archives_use_native_zip_backend_case_insensitively()
{
    assert_eq!(
        archive_backend(Path::new("package.WRAP")),
        ArchiveBackend::NativeZip
    );
    assert_eq!(
        archive_backend(Path::new("package.7z")),
        ArchiveBackend::SevenZip
    );
}

#[test]
fn unsupported_zip_compression_routes_to_seven_zip()
{
    let root = test_root("zip_method_fallback");
    let package = root.join("deflate64.zip");
    write_zip_with_method(&package, SAMPLE_ZIP_METHOD);
    assert_eq!(archive_backend(&package), ArchiveBackend::SevenZip);
    assert!(
        list_archive_entries_native(&package)
            .fixture("the test fixture is created before this assertion reads it")
            .is_none(),
        "the native listing yields to the 7-Zip backend"
    );
    let normal = root.join("normal.zip");
    write_zip_package(&normal, &[("a.txt", "x")]);
    assert_eq!(archive_backend(&normal), ArchiveBackend::NativeZip);
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

    /// A structurally valid single-entry zip whose compression method is
/// unusual (9 = Deflate64), the shape the native reader refuses.
pub(super) fn write_zip_with_method(path: &Path, method: u16)
{
    fn push_u16(bytes: &mut Vec<u8>, value: u16)
    {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn push_u32(bytes: &mut Vec<u8>, value: u32)
    {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    let name = b"a";
    let mut bytes: Vec<u8> = Vec::new();
    push_u32(&mut bytes, ZIP_LOCAL_HEADER_SIGNATURE);
    push_u16(&mut bytes, ZIP_VERSION);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, method);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u16(&mut bytes, name.len() as u16);
    push_u16(&mut bytes, 0);
    bytes.extend_from_slice(name);
    let central_offset = bytes.len() as u32;
    push_u32(&mut bytes, ZIP_CENTRAL_HEADER_SIGNATURE);
    push_u16(&mut bytes, ZIP_VERSION);
    push_u16(&mut bytes, ZIP_VERSION);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, method);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u16(&mut bytes, name.len() as u16);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    bytes.extend_from_slice(name);
    let central_size = (bytes.len() as u32)
        .checked_sub(central_offset)
        .expect("the central directory follows its offset");
    push_u32(&mut bytes, ZIP_END_SIGNATURE);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    push_u16(&mut bytes, 1);
    push_u16(&mut bytes, 1);
    push_u32(&mut bytes, central_size);
    push_u32(&mut bytes, central_offset);
    push_u16(&mut bytes, 0);
    fs::write(path, bytes).fixture("the test fixture is created before this assertion reads it");
}
