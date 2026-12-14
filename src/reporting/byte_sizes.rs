//! Byte counts as readable sizes in binary units.


const BYTE_UNIT_SCALE: f64 = 1024.0;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

pub(crate) fn human_bytes(bytes: u64) -> String
{
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= BYTE_UNIT_SCALE && unit < UNITS.len() - 1
    {
        value /= BYTE_UNIT_SCALE;
        unit += 1;
    }
    return if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    };
}
