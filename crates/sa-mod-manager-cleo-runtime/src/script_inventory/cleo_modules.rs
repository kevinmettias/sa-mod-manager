//! The CLEO script modules folder and their SRTTR header check.

use crate::{CleoLayout, has_extension_equal_to, list_matching};
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

/// SRTTR data files open with this five-byte signature.
pub(super) const SRTTR_MAGIC: [u8; 5] = [0xFF, 0x7F, 0xFE, 0x00, 0x00];

pub(super) const SRTTR_MAGIC_BYTES: usize = 5;

/// Inventory of the package-declared CLEO modules folder: shared script
/// modules loaded via the `modules:` path prefix. Only printed when the folder
/// exists. `.s` modules are validated against their header magic.
pub(super) fn print_cleo_modules(layout: Option<&CleoLayout>)
{
    let Some(dir) = layout.map(|layout| layout.modules.as_path()) else
    {
        return;
    };
    if !fs::is_dir(dir)
    {
        return;
    }
    let files = list_matching(dir, |_| true);
    inventory_println!("CLEO modules   : {}", files.len());
    for path in &files
    {
        let tag = if has_extension_equal_to(path, "s") && !is_cleo_module(path)
        {
            "  [invalid module header]"
        }
        else
        {
            ""
        };
        inventory_println!("  {}{tag}", path.display());
    }
}

/// A compiled CLEO module (`.s`) begins with the CLEO segment-header magic
/// `FF 7F FE 00 00` (from `CModuleSystem`). Used to flag mislabeled/corrupt
/// modules, the way [`is_pe_image`] validates plugins.
pub fn is_cleo_module(path: &Path) -> bool
{
    use std::io::Read;
    let Ok(mut file) = fs::File::open(path) else
    {
        return false;
    };
    let mut magic = [0u8; SRTTR_MAGIC_BYTES];
    return file.read_exact(&mut magic).is_ok() && magic == SRTTR_MAGIC;
}

/// A valid SRTTR header followed by two payload bytes.
pub const SAMPLE_SRTTR_FILE: [u8; 7] = [0xFF, 0x7F, 0xFE, 0x00, 0x00, 0x01, 0x02];
