//! File counts for the content folders of a game other than GTA SA.

use super::{Path, collect_files_recursive};

/// The package-declared loose content folders and how many files each holds.
pub(super) fn print_adapter_content_folders(
    game_root: &Path,
    context: &crate::game::GameContext,
)
{
    let spec = context
        .adopt_spec()
        .or_else(|| context.compiled_adopt_spec());
    let Some(spec) = spec else
    {
        return;
    };
    if spec.style != Some(crate::model::AdoptStyle::Loose)
    {
        return;
    }
    println!();
    for folder in &spec.folders
    {
        let path = game_root.join(folder);
        let count = collect_files_recursive(&path)
            .map(|files| files.len())
            .unwrap_or(0);
        println!("{:28} {} file(s)", format!("{folder}/"), count);
    }
}
