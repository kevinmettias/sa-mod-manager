//! GTA IV save name matching and the in-game recency key used to break
//! modification-time ties between cloud-synced saves.

use std::fs;
use std::io::Read;
use std::path::Path;

/// The order key of a GTA IV save: its in-game play timer first, then its
/// in-game date and time.
pub type SaveRecencyKey = (u64, u64);

/// Whether `name` is a GTA IV / EFLC save slot (`SGTA400` through `SGTA414`).
pub fn is_save_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let Some(digits) = lower.strip_prefix("sgta4") else
    {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}

/// Read the in-game recency of a GTA IV save without interpreting the whole
/// file. Returns `None` when the file does not have the documented framing or
/// holds implausible date fields, so an edited or foreign file never decides
/// the order on its own.
pub fn recency_key(path: &Path, name: &str) -> Option<SaveRecencyKey>
{
    if !is_save_name(name)
    {
        return None;
    }
    let mut header = [0u8; 0x160];
    let mut file = fs::File::open(path).ok()?;
    file.read_exact(&mut header).ok()?;
    return recency_key_bytes(&header, name);
}

/// Parse the in-game recency key from a save file's header bytes.
pub fn recency_key_bytes(header: &[u8], name: &str) -> Option<SaveRecencyKey>
{
    if !is_save_name(name)
    {
        return None;
    }
    let has_bytes = |offset: usize, expected: &[u8]| {
        return header
            .get(offset..offset.saturating_add(expected.len()))
            .is_some_and(|bytes| bytes == expected);
    };
    if !has_bytes(0x0c, b"SAVE") || !has_bytes(0x110, b"BLOCK")
    {
        return None;
    }
    let word = |offset: usize| -> Option<u32> {
        return Some(u32::from_le_bytes(
            header
                .get(offset..offset.saturating_add(4))?
                .try_into()
                .ok()?,
        ));
    };
    let month = word(0x141)?;
    let day = word(0x145)?;
    let hour = word(0x149)?;
    let minute = word(0x14d)?;
    let game_timer = u64::from(word(0x159)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour >= 24
        || minute >= 60
    {
        return None;
    }
    let date_ordinal = u64::from(
        month
            .saturating_mul(32)
            .saturating_add(day)
            .saturating_mul(24)
            .saturating_add(hour)
            .saturating_mul(60)
            .saturating_add(minute),
    );
    return Some((game_timer, date_ordinal));
}

/// A minimal GTA IV PC save with the documented header and block framing,
/// carrying the block 0 simple-vars fields the recency key reads. Tests use it
/// to make two saves differ in content and in-game time.
pub fn sample_save_bytes(
    game_timer: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
) -> Vec<u8>
{
    let mut bytes = vec![0u8; 0x110];
    if let Some(version) = bytes.get_mut(0..4)
    {
        version.copy_from_slice(&57u32.to_le_bytes());
    }
    if let Some(tag) = bytes.get_mut(0x0c..0x10)
    {
        tag.copy_from_slice(b"SAVE");
    }
    let mission: Vec<u16> = "Do You Have Protection?".encode_utf16().collect();
    for (index, unit) in mission.iter().enumerate()
    {
        let start = index.saturating_mul(2).saturating_add(0x10);
        if let Some(slot) = bytes.get_mut(start..start.saturating_add(2))
        {
            slot.copy_from_slice(&unit.to_le_bytes());
        }
    }
    bytes.extend_from_slice(b"BLOCK");
    bytes.extend_from_slice(&0xb9u32.to_le_bytes());
    let mut payload = vec![0u8; 0xb0];
    let put = |payload: &mut [u8], anchor_plus: usize, value: u32| {
        let offset = anchor_plus.saturating_sub(4);
        if let Some(slot) = payload.get_mut(offset..offset.saturating_add(4))
        {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    };
    put(&mut payload, 0x2c, month);
    put(&mut payload, 0x30, day);
    put(&mut payload, 0x34, hour);
    put(&mut payload, 0x38, minute);
    put(&mut payload, 0x44, game_timer);
    bytes.extend_from_slice(&payload);
    for _ in 1..32
    {
        bytes.extend_from_slice(b"BLOCK");
        bytes.extend_from_slice(&9u32.to_le_bytes());
    }
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(b"END\0");
    return bytes;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str, bytes: &[u8]) -> std::path::PathBuf
    {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-save-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let path = root.join("SGTA404");
        std::fs::write(&path, bytes).expect("write save fixture");
        return path;
    }

    #[test]
    fn accepts_only_gta_iv_slot_names()
    {
        assert!(is_save_name("SGTA400"));
        assert!(is_save_name("sgta414"));
        assert!(!is_save_name("SGTA4"));
        assert!(!is_save_name("SGTA5xx"));
        assert!(!is_save_name("GTASAsf1.b"));
    }

    #[test]
    fn parses_a_valid_save_and_refuses_implausible_dates()
    {
        let path = fixture("valid", &sample_save_bytes(14_549_870, 1, 8, 6, 5));
        assert_eq!(recency_key(&path, "SGTA404"), Some((14_549_870, 57_965)));
        std::fs::remove_dir_all(path.parent().expect("fixture root")).expect("remove fixture root");
        let broken = fixture("invalid-date", &sample_save_bytes(14_549_870, 13, 8, 6, 5));
        assert_eq!(recency_key(&broken, "SGTA404"), None);
        std::fs::remove_dir_all(broken.parent().expect("fixture root")).expect("remove fixture root");
    }
}
