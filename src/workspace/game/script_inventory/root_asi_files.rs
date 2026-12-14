//! The ASI plugins sitting in the game root.

use super::PathBuf;

pub(in crate::workspace::game) fn print_root_asi_files(asi_files: Vec<PathBuf>)
{
    println!("root ASI files : {}", asi_files.len());
    for path in asi_files
    {
        println!("  {}", path.display());
    }
}
