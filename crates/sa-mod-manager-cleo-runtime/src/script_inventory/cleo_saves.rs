//! The CLEO runtime save-data folder.

use crate::{CleoLayout, list_matching};

/// Inventory of the package-declared CLEO saves folder — runtime-generated
/// per-script save data, not mod content. Only printed when the folder exists.
pub(super) fn print_cleo_saves(layout: Option<&CleoLayout>)
{
    let Some(dir) = layout.and_then(|layout| layout.saves.as_deref()) else
    {
        return;
    };
    if !dir.is_dir()
    {
        return;
    }
    let files = list_matching(dir, |_| true);
    println!(
        "CLEO saves     : {} (runtime user data, not mod content)",
        files.len()
    );
}
