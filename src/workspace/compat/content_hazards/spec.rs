//! Package-declared content hazard detectors: rules in `hazards.toml` examine
//! the profile's deploying content and the game root.

use super::super::is_runtime_layer_file;
use super::{
    AppError, ARCHIVE_SAMPLE_LIMIT, BTreeSet, ContentEntry, Path, build_content_index,
    identity_mod_ids, indexed_mods, is_deployed_by_run, layered_overlay_conflicts_with_prefix,
};
use crate::capabilities::package_store::{HazardRuleSpec, HazardsSpec};
use crate::model::HazardRuleKind;

pub(crate) fn collect_spec_warnings(
    game_root: &Path,
    profile_name: &str,
    spec: &HazardsSpec,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(game_root, &mods);
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    let mut warnings = Vec::new();
    for rule in &spec.rules
    {
        evaluate_rule(
            rule,
            game_root,
            &index.entries,
            &targets,
            &copying_providers,
            &mut warnings,
        );
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

fn evaluate_rule(
    rule: &HazardRuleSpec,
    game_root: &Path,
    entries: &[ContentEntry],
    targets: &BTreeSet<String>,
    copying_providers: &dyn Fn(&ContentEntry) -> Vec<String>,
    warnings: &mut Vec<String>,
)
{
    match rule.kind
    {
        HazardRuleKind::ProvidersFile =>
        {
            let Some(path) = rule.path.as_deref() else
            {
                return;
            };
            let wanted = path.to_ascii_lowercase();
            let mut providers: Vec<String> = Vec::new();
            for entry in entries
            {
                if entry.target.to_ascii_lowercase() == wanted
                {
                    providers.extend(copying_providers(entry));
                }
            }
            if providers.is_empty()
            {
                return;
            }
            providers.sort();
            providers.dedup();
            warnings.push(render_message(
                &rule.message,
                providers.len(),
                &providers.join(", "),
                "",
            ));
        }
        HazardRuleKind::ReplacedFile =>
        {
            let Some(path) = rule.path.as_deref() else
            {
                return;
            };
            let wanted = path.to_ascii_lowercase();
            for entry in entries
            {
                if entry.target.to_ascii_lowercase() != wanted
                {
                    continue;
                }
                let providers = copying_providers(entry);
                if providers.is_empty()
                {
                    continue;
                }
                warnings.push(render_message(
                    &rule.message,
                    providers.len(),
                    &providers.join(", "),
                    "",
                ));
            }
        }
        HazardRuleKind::ReplacedSuffix =>
        {
            let Some(suffix) = rule.suffix.as_deref() else
            {
                return;
            };
            let wanted = suffix.to_ascii_lowercase();
            let mut replaced: Vec<String> = Vec::new();
            for entry in entries
            {
                if !entry.target.to_ascii_lowercase().ends_with(&wanted)
                    || copying_providers(entry).is_empty()
                {
                    continue;
                }
                replaced.push(entry.target.clone());
            }
            if replaced.is_empty()
            {
                return;
            }
            replaced.sort();
            replaced.dedup();
            let sample: Vec<String> = replaced
                .iter()
                .take(ARCHIVE_SAMPLE_LIMIT)
                .cloned()
                .collect();
            warnings.push(render_message(
                &rule.message,
                replaced.len(),
                "",
                &sample.join(", "),
            ));
        }
        HazardRuleKind::MissingLoader =>
        {
            let count = entries
                .iter()
                .filter(|entry| target_matches(rule, &entry.target))
                .count();
            if count == 0
            {
                return;
            }
            let folders: Vec<&str> = if rule.folders.is_empty()
            {
                vec![""]
            }
            else
            {
                rule.folders.iter().map(String::as_str).collect()
            };
            let loader_present = |name: &str| -> bool {
                for folder in &folders
                {
                    let present_file = if folder.is_empty()
                    {
                        game_root.join(name).is_file()
                    }
                    else
                    {
                        game_root.join(folder).join(name).is_file()
                    };
                    if present_file || is_deployed_by_run(targets, &[*folder], name)
                    {
                        return true;
                    }
                }
                return false;
            };
            if !rule
                .when_loaders_present
                .iter()
                .all(|name| loader_present(name))
            {
                return;
            }
            if rule.loaders.iter().any(|name| loader_present(name))
            {
                return;
            }
            warnings.push(render_message(&rule.message, count, "", ""));
        }
        HazardRuleKind::DuplicateLoaders =>
        {
            if rule
                .loaders
                .iter()
                .all(|name| game_root.join(name).is_file())
            {
                warnings.push(render_message(&rule.message, 0, "", ""));
            }
        }
        HazardRuleKind::LayeredOverlay =>
        {
            let Some(prefix) = rule.prefix.as_deref() else
            {
                return;
            };
            let conflicts = layered_overlay_conflicts_with_prefix(targets, prefix);
            if conflicts.is_empty()
            {
                return;
            }
            let sample: Vec<String> = conflicts
                .iter()
                .take(ARCHIVE_SAMPLE_LIMIT)
                .cloned()
                .collect();
            warnings.push(render_message(
                &rule.message,
                conflicts.len(),
                "",
                &sample.join(", "),
            ));
        }
        HazardRuleKind::FolderRequiresPatch =>
        {
            let Some(prefix) = rule.prefix.as_deref() else
            {
                return;
            };
            let wanted = prefix.to_ascii_lowercase();
            let count = entries
                .iter()
                .filter(|entry| entry.target.to_ascii_lowercase().starts_with(&wanted))
                .count();
            if count == 0
            {
                return;
            }
            if !patch_is_present(rule, game_root, targets)
            {
                warnings.push(render_message(&rule.message, count, "", ""));
            }
        }
    }
}

/// Whether a marker of the patch is in the game folder already, or the run
/// puts it there from the profile's own mods. A run never copies runtime-layer
/// files, so those do not count.
fn patch_is_present(rule: &HazardRuleSpec, game_root: &Path, targets: &BTreeSet<String>) -> bool
{
    let comparable = |path: &str| -> String {
        return path.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
    };
    let deployed: Vec<String> = targets
        .iter()
        .filter(|target| return !is_runtime_layer_file(Path::new(target.as_str())))
        .map(|target| return comparable(target))
        .collect();
    let file_is_present = |file: &String| -> bool {
        let wanted = comparable(file);
        return game_root.join(file).is_file() || deployed.contains(&wanted);
    };
    let folder_is_present = |folder: &String| -> bool {
        let inside = format!("{}/", comparable(folder));
        return game_root.join(folder).is_dir()
            || deployed.iter().any(|target| return target.starts_with(&inside));
    };
    return rule.marker_files.iter().any(file_is_present)
        || rule.marker_dirs.iter().any(folder_is_present);
}

fn target_matches(rule: &HazardRuleSpec, target: &str) -> bool
{
    let lower = target.to_ascii_lowercase();
    if let Some(prefix) = rule.prefix.as_deref()
    {
        return lower.starts_with(&prefix.to_ascii_lowercase());
    }
    if let Some(suffix) = rule.suffix.as_deref()
    {
        return lower.ends_with(&suffix.to_ascii_lowercase());
    }
    return false;
}

fn render_message(template: &str, count: usize, providers: &str, sample: &str) -> String
{
    return template
        .replace("{count}", &count.to_string())
        .replace("{providers}", providers)
        .replace("{sample}", sample);
}
