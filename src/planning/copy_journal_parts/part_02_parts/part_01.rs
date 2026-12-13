/// A SHA-256 digest is 64 hex characters.
const SHA256_HEX_BYTES: usize = 64;

use sha2::{Digest, Sha256};

/// Durably flush the shared journal (under its lock).
fn sync_shared_journal(journal: &SharedJournal) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.flush().with_context(|| "flush journal")?;
    guard.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

/// Flush the journal file's buffered contents through to durable storage.
///
/// On Windows this maps to `FlushFileBuffers`; the journal is opened for
/// writing so the call is permitted.
pub(super) fn sync_journal(journal: &mut fs::File) -> Result<(), AppError>
{
    journal.flush().with_context(|| "flush journal")?;
    journal.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

pub(super) fn file_hash(path: &Path) -> Result<String, AppError>
{
    return Ok(file_hashes(path)?.0);
}

/// One streaming pass yielding the journal's FNV hash and a content-addressing
/// SHA-256. The store key uses SHA-256 so a non-cryptographic FNV collision can
/// never deduplicate two different originals into one backup.
pub(super) fn file_hashes(path: &Path) -> Result<(String, String), AppError>
{
    // Stream the file through one reused fixed buffer instead of reading it all
    // into a Vec. Folding FNV chunk-by-chunk yields the same hash as folding the
    // whole file, so existing journal hashes still verify.
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buffer = [0u8; HASH_BUFFER_BYTES];
    let mut hash = FNV_OFFSET;
    let mut sha = Sha256::new();
    // unbounded-loop: allow: streaming stops when File::read reports EOF with a zero-byte read
    loop
    {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("read {}", path.display()))?;
        if read == 0
        {
            break;
        }
        sha.update(&buffer[..read]);
        for &byte in &buffer[..read]
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    let mut hex = String::with_capacity(SHA256_HEX_BYTES);
    for byte in sha.finalize()
    {
        hex.push_str(&format!("{byte:02x}"));
    }
    return Ok((format!("fnv64:{hash:016x}"), format!("sha256:{hex}")));
}

#[cfg(test)]
mod tests
{
    use super::*;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
}
