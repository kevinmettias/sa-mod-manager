//! What a Windows crash dump says about its crash: the exception, the module and offset it happened at, and the memory it touched.
//!
//! Only the header, the exception and the module list are read, by seeking, so
//! a full-memory dump of several gigabytes costs a few small reads.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// "MDMP", the first four bytes of every minidump.
const SIGNATURE: u32 = 0x504D_444D;
const MODULE_LIST_STREAM: u32 = 4;
const EXCEPTION_STREAM: u32 = 6;
const MISC_INFO_STREAM: u32 = 15;
/// `MINIDUMP_MISC1_PROCESS_TIMES`: the misc info holds the process's creation time.
const MISC_PROCESS_TIMES: u32 = 0x2;
/// Bytes of one `MINIDUMP_MODULE`.
const MODULE_ENTRY_BYTES: u64 = 108;
/// A dump with more streams or modules than this is not one Windows wrote.
const STREAM_LIMIT: u32 = 4096;
const MODULE_LIMIT: u32 = 16_384;
/// The longest module path read, in UTF-16 units.
const NAME_LIMIT: u32 = 1024;
/// Exception codes whose first two parameters say what was accessed, and how.
const ACCESS_VIOLATION: u32 = 0xC000_0005;
const IN_PAGE_ERROR: u32 = 0xC000_0006;

/// How a faulting instruction touched memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access
{
    Read(u64),
    Write(u64),
    /// Running code where none may run (data execution prevention).
    Execute(u64),
}

/// The crash a dump records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DumpFault
{
    pub(crate) code: u32,
    pub(crate) address: u64,
    /// The file name of the module the faulting address is in, when one holds it.
    pub(crate) module: Option<String>,
    pub(crate) offset: Option<u64>,
    pub(crate) access: Option<Access>,
    /// Seconds from the process's start to the dump, when the dump records both.
    pub(crate) ran_for_seconds: Option<u64>,
}

/// Read the crash a dump records. A dump without an exception (one written of
/// a running program) is an error, as is a file that is not a minidump.
pub(crate) fn read_fault(path: &Path) -> Result<DumpFault, String>
{
    let mut file = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let header = read_bytes(&mut file, 0, 32)?;
    if u32_at(&header, 0) != SIGNATURE
    {
        return Err(format!("{} is not a minidump", path.display()));
    }
    let stream_count = u32_at(&header, 8);
    let directory = u64::from(u32_at(&header, 12));
    if stream_count > STREAM_LIMIT
    {
        return Err(format!("{} declares {stream_count} streams", path.display()));
    }
    let entries = read_bytes(&mut file, directory, (stream_count as usize).saturating_mul(12))?;
    let mut exception = None;
    let mut modules = None;
    let mut misc = None;
    for index in 0..stream_count as usize
    {
        let at = index.saturating_mul(12);
        let kind = u32_at(&entries, at);
        let rva = u64::from(u32_at(&entries, at.saturating_add(8)));
        match kind
        {
            EXCEPTION_STREAM => exception = Some(rva),
            MODULE_LIST_STREAM => modules = Some(rva),
            MISC_INFO_STREAM => misc = Some(rva),
            _ => {}
        }
    }
    let exception = exception.ok_or_else(|| format!("{} records no exception", path.display()))?;
    // MINIDUMP_EXCEPTION_STREAM: thread id and alignment, then MINIDUMP_EXCEPTION.
    let record = read_bytes(&mut file, exception, 56)?;
    let code = u32_at(&record, 8);
    let address = u64_at(&record, 24);
    let parameters = u32_at(&record, 32);
    let access = if (code == ACCESS_VIOLATION || code == IN_PAGE_ERROR) && parameters >= 2
    {
        let target = u64_at(&record, 48);
        match u64_at(&record, 40)
        {
            0 => Some(Access::Read(target)),
            1 => Some(Access::Write(target)),
            8 => Some(Access::Execute(target)),
            _ => None,
        }
    }
    else
    {
        None
    };
    let holder = match modules
    {
        Some(rva) => module_holding(&mut file, rva, address)?,
        None => None,
    };
    let (module, offset) = match holder
    {
        Some((name, base)) => (Some(name), Some(address.saturating_sub(base))),
        None => (None, None),
    };
    let dumped_at = u64::from(u32_at(&header, 20));
    let ran_for_seconds = match misc
    {
        Some(rva) =>
        {
            let info = read_bytes(&mut file, rva, 16)?;
            let created = u64::from(u32_at(&info, 12));
            (u32_at(&info, 4) & MISC_PROCESS_TIMES != 0 && created > 0 && dumped_at >= created).then(|| dumped_at.saturating_sub(created))
        }
        None => None,
    };
    return Ok(DumpFault { code, address, module, offset, access, ran_for_seconds });
}

/// The file name and base of the module whose image holds `address`.
fn module_holding(file: &mut File, list: u64, address: u64) -> Result<Option<(String, u64)>, String>
{
    let count = u32_at(&read_bytes(file, list, 4)?, 0);
    if count > MODULE_LIMIT
    {
        return Err(format!("the module list declares {count} modules"));
    }
    for index in 0..u64::from(count)
    {
        let at = list.saturating_add(4).saturating_add(index.saturating_mul(MODULE_ENTRY_BYTES));
        let entry = read_bytes(file, at, MODULE_ENTRY_BYTES as usize)?;
        let base = u64_at(&entry, 0);
        let size = u64::from(u32_at(&entry, 8));
        if address < base || address >= base.saturating_add(size)
        {
            continue;
        }
        let name_rva = u64::from(u32_at(&entry, 20));
        let length = u32_at(&read_bytes(file, name_rva, 4)?, 0) / 2;
        let units = read_bytes(file, name_rva.saturating_add(4), (length.min(NAME_LIMIT) as usize).saturating_mul(2))?;
        let wide: Vec<u16> = units
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes(<[u8; 2]>::try_from(pair).unwrap_or_default()))
            .collect();
        let full = String::from_utf16_lossy(&wide);
        let name = full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string();
        return Ok(Some((name, base)));
    }
    return Ok(None);
}

fn read_bytes(file: &mut File, at: u64, length: usize) -> Result<Vec<u8>, String>
{
    let mut buffer = vec![0u8; length];
    file.seek(SeekFrom::Start(at)).map_err(|err| err.to_string())?;
    file.read_exact(&mut buffer).map_err(|err| format!("the dump ends before byte {}: {err}", at.saturating_add(length as u64)))?;
    return Ok(buffer);
}

/// The little-endian word at `at`; zero past the end, which [`read_bytes`]
/// rules out by reading every field it is asked for.
fn u32_at(bytes: &[u8], at: usize) -> u32
{
    let word = at.checked_add(4).and_then(|end| bytes.get(at..end)).and_then(|slice| <[u8; 4]>::try_from(slice).ok());
    return word.map_or(0, u32::from_le_bytes);
}

fn u64_at(bytes: &[u8], at: usize) -> u64
{
    let word = at.checked_add(8).and_then(|end| bytes.get(at..end)).and_then(|slice| <[u8; 8]>::try_from(slice).ok());
    return word.map_or(0, u64::from_le_bytes);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A minidump with only what [`read_fault`] reads: a header, a directory of
    /// two streams, an access violation and one module.
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn synthetic_dump(code: u32, address: u64, operation: u64, target: u64) -> Vec<u8>
    {
        let mut bytes = vec![0u8; 32];
        bytes[0..4].copy_from_slice(&SIGNATURE.to_le_bytes());
        bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&32u32.to_le_bytes());
        let exception_rva = 32 + 24;
        let modules_rva = exception_rva + 168;
        let name_rva = modules_rva + 4 + MODULE_ENTRY_BYTES as usize;
        let mut directory = Vec::new();
        for (kind, size, rva) in [(EXCEPTION_STREAM, 168u32, exception_rva), (MODULE_LIST_STREAM, 112, modules_rva)]
        {
            directory.extend_from_slice(&kind.to_le_bytes());
            directory.extend_from_slice(&size.to_le_bytes());
            directory.extend_from_slice(&(rva as u32).to_le_bytes());
        }
        bytes.extend_from_slice(&directory);
        let mut exception = vec![0u8; 168];
        exception[8..12].copy_from_slice(&code.to_le_bytes());
        exception[24..32].copy_from_slice(&address.to_le_bytes());
        exception[32..36].copy_from_slice(&2u32.to_le_bytes());
        exception[40..48].copy_from_slice(&operation.to_le_bytes());
        exception[48..56].copy_from_slice(&target.to_le_bytes());
        bytes.extend_from_slice(&exception);
        let mut modules = vec![0u8; 4 + MODULE_ENTRY_BYTES as usize];
        modules[0..4].copy_from_slice(&1u32.to_le_bytes());
        modules[4..12].copy_from_slice(&0x0040_0000u64.to_le_bytes());
        modules[12..16].copy_from_slice(&0x0050_0000u32.to_le_bytes());
        modules[24..28].copy_from_slice(&(name_rva as u32).to_le_bytes());
        bytes.extend_from_slice(&modules);
        let name: Vec<u16> = "C:\\Games\\Skylark\\Skylark.exe".encode_utf16().collect();
        bytes.extend_from_slice(&((name.len() * 2) as u32).to_le_bytes());
        for unit in name
        {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        return bytes;
    }

    fn written(name: &str, bytes: &[u8]) -> std::path::PathBuf
    {
        let path = std::env::temp_dir().join(format!("sa-mod-manager-minidump-{}-{name}.dmp", std::process::id()));
        std::fs::write(&path, bytes).expect("write the synthetic dump");
        return path;
    }

    #[test]
    fn a_dump_names_the_module_offset_and_memory_of_its_crash()
    {
        let path = written("read", &synthetic_dump(ACCESS_VIOLATION, 0x005B_27B9, 0, 0x2F44_100C));
        let fault = read_fault(&path).expect("the dump reads");
        std::fs::remove_file(&path).expect("remove the synthetic dump");
        assert_eq!(fault.code, ACCESS_VIOLATION);
        assert_eq!(fault.module.as_deref(), Some("Skylark.exe"));
        assert_eq!(fault.offset, Some(0x001B_27B9));
        assert_eq!(fault.access, Some(Access::Read(0x2F44_100C)));
        assert_eq!(fault.ran_for_seconds, None);
    }

    #[test]
    fn a_fault_outside_every_module_and_a_file_that_is_no_dump_say_so()
    {
        let path = written("outside", &synthetic_dump(ACCESS_VIOLATION, 0x7000_0000, 8, 0x7000_0000));
        let fault = read_fault(&path).expect("the dump reads");
        std::fs::remove_file(&path).expect("remove the synthetic dump");
        assert_eq!(fault.module, None);
        assert_eq!(fault.access, Some(Access::Execute(0x7000_0000)));

        let path = written("not-a-dump", b"not a minidump at all, only text");
        let error = read_fault(&path).expect_err("text is no dump");
        std::fs::remove_file(&path).expect("remove the file");
        assert!(error.contains("is not a minidump"), "{error}");
    }
}
