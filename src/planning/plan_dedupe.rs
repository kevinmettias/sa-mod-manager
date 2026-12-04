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

/// Two selected options whose trees land on the same destination and ship the
/// same relative file: only one can win at deploy time, so the choice set is
/// contradictory rather than additive.
pub(crate) struct OptionCollision
{
    pub(crate) first: String,
    pub(crate) second: String,
    pub(crate) target: String,
    pub(crate) shared: Vec<String>,
}

struct OptionSource
{
    source: String,
    target: String,
    relative_paths: BTreeSet<String>,
    overlay: bool,
}

/// Pairs of selected option roots that install the same file to the same
/// destination. A root marked as an overlay of another tree is a deliberate
/// config replacement (MixSets' settings ini over its payload ini), not a
/// contradictory choice, so it never participates.
pub(crate) fn selected_option_collisions(
    operations: &[InstallOperation],
    report: &PackageReport,
) -> Vec<OptionCollision>
{
    let sources: Vec<OptionSource> = operations
        .iter()
        .filter(|operation| option_source(report, &operation.source_root))
        .map(|operation| OptionSource {
            source: normalize_path(&operation.source_root),
            target: operation_target_key(operation),
            relative_paths: relative_paths_under(report, &operation.source_root),
            overlay: operation
                .notes
                .iter()
                .any(|note| note.starts_with("overlay of `")),
        })
        .collect();
    let mut collisions = Vec::new();
    for left in 0..sources.len()
    {
        for right in (left + 1)..sources.len()
        {
            let first = &sources[left];
            let second = &sources[right];
            let overlay = first.overlay || second.overlay;
            let same_destination = first.target == second.target;
            if overlay || !same_destination
            {
                continue;
            }
            let shared = shared_relative_paths(&first.relative_paths, &second.relative_paths);
            if shared.is_empty()
            {
                continue;
            }
            collisions.push(OptionCollision {
                first: first.source.clone(),
                second: second.source.clone(),
                target: first.target.clone(),
                shared,
            });
        }
    }
    return collisions;
}

/// The plan-facing warning for a contradictory selection. Deploy order decides
/// the winner silently, so the message names the options and the files both
/// would write.
pub(crate) fn option_collision_message(collision: &OptionCollision) -> String
{
    const EXAMPLES: usize = 3;
    let shown: Vec<&str> = collision
        .shared
        .iter()
        .take(EXAMPLES)
        .map(String::as_str)
        .collect();
    let mut files = shown.join("`, `");
    if collision.shared.len() > EXAMPLES
    {
        files.push_str(&format!("` and {} more", collision.shared.len() - EXAMPLES));
    }
    return format!(
        "selected options `{}` and `{}` install {} shared file(s) into {} (`{files}`); only one variant can be active",
        collision.first,
        collision.second,
        collision.shared.len(),
        collision.target
    );
}

fn option_source(report: &PackageReport, source: &str) -> bool
{
    let source = normalize_path(source);
    return report.option_groups.iter().any(|option| {
        let option = normalize_path(option);
        !option.is_empty() && (source == option || source.starts_with(&format!("{option}/")))
    });
}

fn relative_paths_under(report: &PackageReport, source: &str) -> BTreeSet<String>
{
    let source = normalize_path(source);
    let prefix = format!("{source}/");
    let mut paths = BTreeSet::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let relative = if source == "."
        {
            Some(path.clone())
        }
        else if path == source
        {
            Some(file_name(&path).to_string())
        }
        else
        {
            path.strip_prefix(&prefix).map(str::to_string)
        };
        if let Some(relative) = relative
        {
            paths.insert(relative.to_ascii_lowercase());
        }
    }
    return paths;
}

fn shared_relative_paths(
    first: &BTreeSet<String>,
    second: &BTreeSet<String>,
) -> Vec<String>
{
    return first.intersection(second).cloned().collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn shared_relative_paths_are_the_overlap()
    {
        let first: BTreeSet<String> = [
            "models/txd/loadscs.txd".to_string(),
            "readme.txt".to_string(),
        ]
        .into();
        let second: BTreeSet<String> =
            ["models/txd/loadscs.txd".to_string()].into();
        assert_eq!(
            shared_relative_paths(&first, &second),
            vec!["models/txd/loadscs.txd"]
        );
    }

    #[test]
    fn the_collision_message_names_both_options_and_the_shared_file()
    {
        let collision = OptionCollision {
            first: "Loadscreens 2K Definitive".to_string(),
            second: "Loadscreens 4K Definitive".to_string(),
            target: "f:/game/modloader/100".to_string(),
            shared: vec!["models/txd/loadscs.txd".to_string()],
        };
        let message = option_collision_message(&collision);
        assert!(message.contains("`Loadscreens 2K Definitive`"), "{message}");
        assert!(message.contains("`Loadscreens 4K Definitive`"), "{message}");
        assert!(message.contains("loadscs.txd"), "{message}");
        assert!(message.contains("only one variant can be active"), "{message}");
    }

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
