//! Byte counts as readable sizes in binary units.


const BYTE_UNIT_SCALE: f64 = 1024.0;

const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

pub(crate) fn human_bytes(bytes: u64) -> String
{
    let [byte_unit, larger_units @ ..] = UNITS;
    let mut value = bytes as f64;
    let mut scaled_unit = None;
    for unit in larger_units
    {
        if value < BYTE_UNIT_SCALE
        {
            break;
        }
        value /= BYTE_UNIT_SCALE;
        scaled_unit = Some(unit);
    }
    return match scaled_unit
    {
        Some(unit) => format!("{value:.1} {unit}"),
        None => format!("{bytes} {byte_unit}"),
    };
}
