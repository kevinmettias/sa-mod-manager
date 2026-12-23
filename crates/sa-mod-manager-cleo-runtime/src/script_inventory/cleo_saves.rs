//! The CLEO runtime save-data folder.

use sa_mod_manager_file_system::sandbox_fs as fs;
use crate::{CleoLayout, list_matching};

/// Inventory of the package-declared CLEO saves folder — runtime-generated
/// per-script save data, not mod content. Only printed when the folder exists.
pub(super) fn print_cleo_saves(layout: Option<&CleoLayout>)
{
    let Some(dir) = layout.and_then(|layout| layout.saves.as_deref()) else
    {
        return;
    };
    if !fs::is_dir(dir)
    {
        return;
    }
    let files = list_matching(dir, |_| true);
    inventory_println!(
        "CLEO saves     : {} (runtime user data, not mod content)",
        files.len()
    );
}
