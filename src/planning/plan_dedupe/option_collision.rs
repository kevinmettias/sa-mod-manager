//! Selected option roots that install the same file to the same destination, and the plan warning that names them.

use crate::prelude::BTreeSet;
use crate::prelude::InstallOperation;
use crate::prelude::PackageReport;
use crate::prelude::file_name;
use crate::prelude::normalize_path;
use super::operation_target_key;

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
        .filter(|operation| is_option_source(report, &operation.source_root))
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
    let mut remaining = sources.as_slice();
    while let Some((first, later)) = remaining.split_first()
    {
        remaining = later;
        for second in later
        {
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

fn is_option_source(report: &PackageReport, source: &str) -> bool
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

pub(super) fn shared_relative_paths(
    first: &BTreeSet<String>,
    second: &BTreeSet<String>,
) -> Vec<String>
{
    return first.intersection(second).cloned().collect();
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

const EXAMPLES: usize = 3;

/// The plan-facing warning for a contradictory selection. Deploy order decides
/// the winner silently, so the message names the options and the files both
/// would write.
pub(crate) fn option_collision_message(collision: &OptionCollision) -> String
{
    let shown: Vec<&str> = collision
        .shared
        .iter()
        .take(EXAMPLES)
        .map(String::as_str)
        .collect();
    let mut files = shown.join("`, `");
    let hidden = collision.shared.len().saturating_sub(EXAMPLES);
    if hidden > 0
    {
        files.push_str(&format!("` and {hidden} more"));
    }
    let mut message = "selected options `".to_string();
    message.push_str(&collision.first);
    message.push_str("` and `");
    message.push_str(&collision.second);
    message.push_str("` install ");
    message.push_str(&collision.shared.len().to_string());
    message.push_str(" shared file(s) into ");
    message.push_str(&collision.target);
    message.push_str(" (`");
    message.push_str(&files);
    message.push_str("`); only one variant can be active");
    return message;
}
