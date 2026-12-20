//! The ASI plugins sitting in the game root.

use std::path::PathBuf;

pub(super) fn print_root_asi_files(asi_files: Vec<PathBuf>)
{
    println!("root ASI files : {}", asi_files.len());
    for path in asi_files
    {
        println!("  {}", path.display());
    }
}
