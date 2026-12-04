use crate::prelude::{
    BTreeSet, InstallOperation, PackageReport, TargetKind, file_name, normalize_path,
};

/// A plan can carry both a whole-folder operation and per-file operations for
/// files inside it. ENB packages are the common case: the readme says to copy
/// the `WrapperVersion` folder to the game root, while the engine-file routing
/// also makes each `enb*.fx`/`d3d9.dll` beside the executable its own root.
/// When the folder operation places a file at exactly the destination the
/// per-file operation would use, the file operation is redundant work that
/// repeats in the journal; keep the folder operation and drop the copy.
pub(crate) fn collapse_covered_file_operations(
    operations: &mut Vec<InstallOperation>,
    report: &PackageReport,
)
{
    let files: BTreeSet<String> = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path).to_ascii_lowercase())
        .collect();
    // Bootstrap operations are journaled as blocked, so they never place a
    // file and cannot cover anything.
    let parents: Vec<(String, String)> = operations
        .iter()
        .filter(|operation| !matches!(operation.target_kind, TargetKind::Bootstrap))
        .map(|operation| (operation_source_key(operation), operation_target_key(operation)))
        .filter(|(source, _)| !files.contains(source))
        .collect();
    let mut kept = Vec::with_capacity(operations.len());
    for operation in operations.drain(..)
    {
        let source = operation_source_key(&operation);
        if files.contains(&source)
            && parent_places_file_at(&parents, &source, &operation_target_key(&operation))
        {
            continue;
        }
        kept.push(operation);
    }
    *operations = kept;
}

fn operation_source_key(operation: &InstallOperation) -> String
{
    return normalize_path(&operation.source_root).to_ascii_lowercase();
}

fn operation_target_key(operation: &InstallOperation) -> String
{
    return normalize_path(&operation.target_root.display().to_string()).to_ascii_lowercase();
}

/// Whether some folder operation copies `source` to the path this file
/// operation targets. The folder's placement is its target joined with the
/// file's path relative to the folder; the file operation's placement is its
/// target joined with the file's own name.
fn parent_places_file_at(parents: &[(String, String)], source: &str, target: &str) -> bool
{
    let wanted = normalize_path(&format!("{target}/{}", file_name(source))).to_ascii_lowercase();
    return parents.iter().any(|(parent_source, parent_target)| {
        let Some(relative) = source.strip_prefix(&(parent_source.clone() + "/")) else {
            return false;
        };
        let placed = normalize_path(&format!("{parent_target}/{relative}")).to_ascii_lowercase();
        return placed == wanted;
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_folder_covers_files_it_places_at_the_same_destination()
    {
        let parents = vec![(
            "wrapperversion".to_string(),
            "f:/game".to_string(),
        )];
        assert!(parent_places_file_at(
            &parents,
            "wrapperversion/enbbloom.fx",
            "f:/game"
        ));
        assert!(parent_places_file_at(
            &parents,
            "wrapperversion/enbseries.ini",
            "f:/game"
        ));
    }

    #[test]
    fn a_whole_package_root_keeps_its_folder_name_so_it_covers_nothing()
    {
        // Copying `.` into the game root places the file at
        // `wrapperversion/enbbloom.fx`, not at `enbbloom.fx`.
        let parents = vec![(".".to_string(), "f:/game".to_string())];
        assert!(!parent_places_file_at(
            &parents,
            "wrapperversion/enbbloom.fx",
            "f:/game"
        ));
    }

    #[test]
    fn a_different_destination_is_not_covered()
    {
        let parents = vec![(
            "wrapperversion".to_string(),
            "f:/game/enbseries".to_string(),
        )];
        assert!(!parent_places_file_at(
            &parents,
            "wrapperversion/enbbloom.fx",
            "f:/game"
        ));
    }
}
