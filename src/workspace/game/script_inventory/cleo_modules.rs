//! The `CLEO/cleo_modules/` script modules and their SRTTR header check.

use super::{Path, list_matching, has_extension_equal_to, fs, cleo_layout};

/// SRTTR data files open with this five-byte signature.
pub(in crate::workspace::game) const SRTTR_MAGIC: [u8; 5] = [0xFF, 0x7F, 0xFE, 0x00, 0x00];

pub(in crate::workspace::game) const SRTTR_MAGIC_BYTES: usize = 5;

/// Inventory of `CLEO/cleo_modules/` — shared script modules (`.s`) loaded via
/// the `modules:` path prefix. Only printed when the folder exists. `.s` modules
/// are validated against their header magic.
pub(in crate::workspace::game) fn print_cleo_modules(game_root: &Path)
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return;
    };
    let dir = layout.modules;
    if !dir.is_dir()
    {
        return;
    }
    let files = list_matching(&dir, |_| true).unwrap_or_default();
    println!("CLEO modules   : {}", files.len());
    for path in &files
    {
        let tag = if has_extension_equal_to(path, "s") && !is_cleo_module(path) {
            "  [invalid module header]"
        } else {
            ""
        };
        println!("  {}{tag}", path.display());
    }
}

/// A compiled CLEO module (`.s`) begins with the CLEO segment-header magic
/// `FF 7F FE 00 00` (from `CModuleSystem`). Used to flag mislabeled/corrupt
/// modules, the way [`is_pe_image`] validates plugins.
pub(in crate::workspace::game) fn is_cleo_module(path: &Path) -> bool
{
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; SRTTR_MAGIC_BYTES];
    return file.read_exact(&mut magic).is_ok() && magic == SRTTR_MAGIC;
}

#[cfg(test)]
/// A valid SRTTR header followed by two payload bytes.
pub(in crate::workspace::game) const SAMPLE_SRTTR_FILE: [u8; 7] = [0xFF, 0x7F, 0xFE, 0x00, 0x00, 0x01, 0x02];
