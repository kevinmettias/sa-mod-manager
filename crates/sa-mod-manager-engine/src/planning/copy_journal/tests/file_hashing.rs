//! Tests that streaming file hashes match a whole-buffer FNV reference.

use super::*;

/// Fixture values: the copy journal under judgment is what these name.
pub(super) const SAMPLE_CHUNKS: usize = 3;

pub(super) const SAMPLE_TAIL_BYTES: usize = 123;

pub(super) const SAMPLE_BYTE_MODULUS: usize = 251;

pub(super) const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;

pub(super) const FNV_PRIME: u64 = 0x100000001b3;

#[test]
fn file_hash_streams_large_files_without_changing_the_result()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-hash-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    let path = root.join("big.img");
    // Larger than HASH_BUFFER_BYTES so hashing spans several read chunks.
    let payload_bytes: Vec<u8> = (0..(HASH_BUFFER_BYTES * SAMPLE_CHUNKS + SAMPLE_TAIL_BYTES))
        .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
        .collect();
    fs::write(&path, &payload_bytes).expect("the test fixture is created before this assertion reads it");

    assert_eq!(file_hash(&path).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(&payload_bytes));

    // An empty file hashes to the FNV offset basis, unchanged by streaming.
    let empty = root.join("empty.bin");
    fs::write(&empty, b"").expect("the test fixture is created before this assertion reads it");
    assert_eq!(file_hash(&empty).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(b""));

    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

pub(super) fn reference_fowler_noll_vo_hash(bytes: &[u8]) -> String
{
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    return format!("fnv64:{hash:016x}");
}
