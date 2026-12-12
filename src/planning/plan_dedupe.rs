/// Fixture values: the deduped plan under judgment is what this names.
#[cfg(test)]
const SAMPLE_COUNT: usize = 2;
use crate::prelude::{
    BTreeMap, BTreeSet, InstallOperation, PackageReport, TargetKind, file_name, normalize_path,
};

/// A plan can carry both a whole-folder operation and narrower operations for
/// content inside it. Two shapes produce this: ENB's readme sentence copies
/// `WrapperVersion` to the game root while the engine-file routing also makes
/// each `enb*.fx` its own root, and a readme that names both `update` and its
/// `update/common` subfolder yields a folder root plus two redundant children.
/// When a broader operation places every file the narrower one would place at
/// exactly the same destination, the narrower operation is duplicate work that
/// repeats in the journal; keep the broader one and drop the copy.
///
/// Only a strictly enclosing source can cover another operation, so two
/// operations that happen to place the same files identically never drop each
/// other. Bootstrap operations are journaled as blocked and never place a file.
pub(crate) fn collapse_covered_operations(
    operations: &mut Vec<InstallOperation>,
    report: &PackageReport,
)
{
    let placements: Vec<Option<BTreeMap<String, String>>> = operations
        .iter()
        .map(|operation| {
            if matches!(operation.target_kind, TargetKind::Bootstrap)
            {
                return None;
            }
            let placed = operation_placements(operation, report);
            return if placed.is_empty() { None } else { Some(placed) };
        })
        .collect();
    let sources: Vec<String> = operations.iter().map(operation_source_key).collect();
    let mut kept = Vec::with_capacity(operations.len());
    for (index, operation) in operations.drain(..).enumerate()
    {
        let Some(own) = &placements[index] else {
            kept.push(operation);
            continue;
        };
        let covered = placements.iter().enumerate().any(|(other, candidate)| {
            let Some(candidate) = candidate else {
                return false;
            };
            let encloses = sources[other] != sources[index]
                && (sources[other] == "."
                    || sources[index].starts_with(&(sources[other].clone() + "/")));
            if !encloses
            {
                return false;
            }
            return own.iter().all(|(file, destination)| {
                candidate
                    .get(file)
                    .is_some_and(|placed| placed == destination)
            });
        });
        if !covered
        {
            kept.push(operation);
        }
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

/// Every package file this operation copies, mapped to its final destination.
/// A file source places its own name under the target; a folder source places
/// each file at its path relative to the folder.
fn operation_placements(
    operation: &InstallOperation,
    report: &PackageReport,
) -> BTreeMap<String, String>
{
    let source = operation_source_key(operation);
    let target = operation_target_key(operation);
    let mut placements = BTreeMap::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let file = normalize_path(&entry.path).to_ascii_lowercase();
        let relative = if source == "."
        {
            Some(file.clone())
        }
        else if file == source
        {
            Some(file_name(&file).to_string())
        }
        else
        {
            file.strip_prefix(&(source.clone() + "/"))
                .map(str::to_string)
        };
        let Some(relative) = relative else {
            continue;
        };
        let destination = normalize_path(&format!("{target}/{relative}")).to_ascii_lowercase();
        placements.insert(file, destination);
    }
    return placements;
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
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{PathBuf, env, fs, unix_now};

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
    fn a_broader_folder_operation_drops_an_identically_placed_child()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-folders-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("update").join("common").join("data"))
            .fixture("create package");
        fs::write(package.join("update").join("common").join("data").join("x.dat"), b"x")
            .fixture("write payload");
        fs::create_dir_all(package.join("update").join("pc").join("data"))
            .fixture("create package");
        fs::write(package.join("update").join("pc").join("data").join("y.dat"), b"y")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("update", game.join("update")),
            test_operation("update/common", game.join("update").join("common")),
            test_operation("update/pc", game.join("update").join("pc")),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(
            operations.len(),
            1,
            "the broader `update` root already places the children: {:?}",
            operations.iter().map(|op| &op.source_root).collect::<Vec<_>>()
        );
        assert_eq!(operations[0].source_root, "update");

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_operation_covers_file_operations_it_places_at_the_same_destination()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-files-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("WrapperVersion")).fixture("create package");
        fs::write(package.join("WrapperVersion").join("enbbloom.fx"), b"shader")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("WrapperVersion", game.clone()),
            test_operation("WrapperVersion/enbbloom.fx", game.clone()),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(operations.len(), 1);
        assert_eq!(operations[0].source_root, "WrapperVersion");

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_different_destination_is_not_covered()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-plan-dedupe-target-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("GTAIV.exe"), b"exe").fixture("write exe");
        let package = root.join("pkg");
        fs::create_dir_all(package.join("WrapperVersion")).fixture("create package");
        fs::write(package.join("WrapperVersion").join("enbbloom.fx"), b"shader")
            .fixture("write payload");
        let report = crate::prelude::analyze_package(&package, &game).fixture("analyze");

        let mut operations = vec![
            test_operation("WrapperVersion", game.clone()),
            test_operation("WrapperVersion/enbbloom.fx", game.join("enbseries")),
        ];
        collapse_covered_operations(&mut operations, &report);
        assert_eq!(
            operations.len(),
            SAMPLE_COUNT,
            "the file lands somewhere the folder does not"
        );

        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_operation(source: &str, target: PathBuf) -> InstallOperation
    {
        return InstallOperation {
            source_root: source.to_string(),
            target_kind: TargetKind::DirectManaged,
            target_root: target,
            file_count: 1,
            total_bytes: 1,
            notes: Vec::new(),
            optional: false,
        };
    }
}
