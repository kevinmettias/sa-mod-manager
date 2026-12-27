//! `readme.toml`: the words a mod's readme uses for places in the game.

use super::{
    KnownFields, LoadedPackage, RuntimeStepSpec, optional_bool_flag, optional_string_list,
    parse_known_fields, required_text, validate_folder_name,
};
use crate::prelude::*;

/// One recognized package layout a package declares in `readme.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct LayoutRuleSpec
{
    pub(crate) id: String,
    pub(crate) all_components: Vec<String>,
    pub(crate) any_components: Vec<String>,
    pub(crate) path_folders: Vec<String>,
    pub(crate) any_segment_names: Vec<String>,
    pub(crate) file_prefix: Option<String>,
    pub(crate) file_suffix: Option<String>,
    pub(crate) numeric_rest_after_prefix: bool,
    pub(crate) text: String,
}

/// How a readme target word finds its package source: by mirrored game
/// folders, by source extensions, or by matching folder/file names.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct SourceHintSpec
{
    pub(crate) target: String,
    pub(crate) extensions: Vec<String>,
    pub(crate) names: Vec<String>,
    pub(crate) mirror_folders: Vec<String>,
    pub(crate) mention_phrases: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct ReadmeSpec
{
    pub(crate) loader_names: Vec<String>,
    pub(crate) loader_veto_phrases: Vec<String>,
    pub(crate) loader_free_phrases: Vec<String>,
    /// Lowercased phrases that make a readme line an offer rather than a step,
    /// beside the words the host knows (`optional`, `bonus`).
    pub(crate) optional_phrases: Vec<String>,
    pub(crate) runtime_steps: Vec<RuntimeStepSpec>,
    pub(crate) layouts: Vec<LayoutRuleSpec>,
    pub(crate) source_hints: Vec<SourceHintSpec>,
}

pub(super) fn merge_readme_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.readme.is_some();
    let mut spec = resolved.readme.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(readme) = &dependency.readme else
        {
            continue;
        };
        for name in &readme.loader_names
        {
            if !spec.loader_names.contains(name)
            {
                spec.loader_names.push(name.clone());
            }
        }
        for phrase in &readme.loader_veto_phrases
        {
            if !spec.loader_veto_phrases.contains(phrase)
            {
                spec.loader_veto_phrases.push(phrase.clone());
            }
        }
        for phrase in &readme.loader_free_phrases
        {
            if !spec.loader_free_phrases.contains(phrase)
            {
                spec.loader_free_phrases.push(phrase.clone());
            }
        }
        for phrase in &readme.optional_phrases
        {
            if !spec.optional_phrases.contains(phrase)
            {
                spec.optional_phrases.push(phrase.clone());
            }
        }
        for step in &readme.runtime_steps
        {
            if !spec.runtime_steps.contains(step)
            {
                spec.runtime_steps.push(step.clone());
            }
        }
        for layout in &readme.layouts
        {
            if !spec.layouts.contains(layout)
            {
                spec.layouts.push(layout.clone());
            }
        }
        for hint in &readme.source_hints
        {
            if !spec.source_hints.contains(hint)
            {
                spec.source_hints.push(hint.clone());
            }
        }
    }
    resolved.readme = (declared
        || !spec.loader_names.is_empty()
        || !spec.loader_veto_phrases.is_empty()
        || !spec.loader_free_phrases.is_empty()
        || !spec.optional_phrases.is_empty()
        || !spec.runtime_steps.is_empty()
        || !spec.layouts.is_empty()
        || !spec.source_hints.is_empty())
    .then_some(spec);
}

/// The lowercased phrases of one list, each with some text in it.
fn phrase_list(table: &toml::Table, path: &Path, section: &str, key: &str) -> Result<Vec<String>, String>
{
    let mut entries = Vec::new();
    for phrase in optional_string_list(table, key)?
    {
        let lower = phrase.trim().to_lowercase();
        if lower.is_empty()
        {
            return Err(format!("{} field `{section}.{key}` has an empty phrase", path.display()));
        }
        entries.push(lower);
    }
    return Ok(entries);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["loader", "instructions", "runtime_step", "layout", "source_hint"]),
    ("loader", &["names", "veto_phrases", "free_phrases"]),
    ("instructions", &["optional_phrases"]),
    ("runtime_step", &["label", "names", "files"]),
    (
        "layout",
        &[
            "id", "all_components", "any_components", "path_folders", "any_segment_names",
            "file_prefix", "file_suffix", "numeric_rest_after_prefix", "text",
        ],
    ),
    ("source_hint", &["target", "extensions", "names", "mirror_folders", "mention_phrases"]),
];

pub(super) fn parse_readme_spec(path: &Path) -> Result<ReadmeSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("loader").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [loader] table", path.display()));
    };
    let loader_names = phrase_list(table, path, "loader", "names")?;
    let loader_veto_phrases = phrase_list(table, path, "loader", "veto_phrases")?;
    let loader_free_phrases = phrase_list(table, path, "loader", "free_phrases")?;
    let optional_phrases = match root.get("instructions")
    {
        None => Vec::new(),
        Some(value) =>
        {
            let Some(instructions) = value.as_table() else
            {
                return Err(format!("{} field `instructions` must be a table", path.display()));
            };
            phrase_list(instructions, path, "instructions", "optional_phrases")?
        }
    };
    let mut runtime_steps = Vec::new();
    if let Some(entries) = root.get("runtime_step")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `runtime_step` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(step) = entry.as_table() else
            {
                return Err(format!("{} runtime_step entries must be tables", path.display()));
            };
            let label = required_text(step, "label")?.trim().to_string();
            let mut names = Vec::new();
            for name in optional_string_list(step, "names")?
            {
                let trimmed = name.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("{} runtime_step name must not be empty", path.display()));
                }
                names.push(trimmed);
            }
            let mut files = Vec::new();
            for file in optional_string_list(step, "files")?
            {
                let trimmed = file.trim().to_string();
                if trimmed.is_empty()
                {
                    return Err(format!("{} runtime_step file must not be empty", path.display()));
                }
                files.push(trimmed);
            }
            if label.is_empty() || names.is_empty() || files.is_empty()
            {
                return Err(format!(
                    "{} runtime_step needs label, names and files",
                    path.display()
                ));
            }
            runtime_steps.push(RuntimeStepSpec { label, names, files });
        }
    }
    let mut layouts = Vec::new();
    let mut layout_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = root.get("layout")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `layout` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(rule) = entry.as_table() else
            {
                return Err(format!("{} layout entries must be tables", path.display()));
            };
            let id = required_text(rule, "id")?.trim().to_string();
            if id.is_empty()
                || !id
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!("{} layout id `{id}` is not a short identifier", path.display()));
            }
            if !layout_ids.insert(id.clone())
            {
                return Err(format!(
                    "{} layout id `{id}` is declared more than once",
                    path.display()
                ));
            }
            let all_components = optional_string_list(rule, "all_components")?;
            let any_components = optional_string_list(rule, "any_components")?;
            for component in all_components.iter().chain(any_components.iter())
            {
                if ComponentId::parse(component).is_err()
                {
                    return Err(format!(
                        "{} layout `{id}` component `{component}` is not a component id",
                        path.display()
                    ));
                }
            }
            let mut path_folders = Vec::new();
            for folder in optional_string_list(rule, "path_folders")?
            {
                validate_folder_name("layout path folder", &folder)?;
                path_folders.push(folder.to_ascii_lowercase());
            }
            let mut any_segment_names = Vec::new();
            for name in optional_string_list(rule, "any_segment_names")?
            {
                let lower = name.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} layout `{id}` segment name `{name}` must be one path segment",
                        path.display()
                    ));
                }
                any_segment_names.push(lower);
            }
            let file_prefix = match rule.get("file_prefix")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} layout `{id}` file_prefix must be a string",
                            path.display()
                        ));
                    };
                    let lower = text.trim().to_ascii_lowercase();
                    if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                    {
                        return Err(format!(
                            "{} layout `{id}` file_prefix must be a file name prefix",
                            path.display()
                        ));
                    }
                    Some(lower)
                }
            };
            let file_suffix = match rule.get("file_suffix")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} layout `{id}` file_suffix must be a string",
                            path.display()
                        ));
                    };
                    let lower = text.trim().to_ascii_lowercase();
                    if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                    {
                        return Err(format!(
                            "{} layout `{id}` file_suffix must be a file name suffix",
                            path.display()
                        ));
                    }
                    Some(lower)
                }
            };
            let numeric_rest_after_prefix =
                optional_bool_flag(rule, "numeric_rest_after_prefix")?;
            if numeric_rest_after_prefix && (file_prefix.is_none() || file_suffix.is_none())
            {
                return Err(format!(
                    "{} layout `{id}` numeric_rest_after_prefix requires file_prefix and file_suffix",
                    path.display()
                ));
            }
            let text = required_text(rule, "text")?.trim().to_string();
            if text.is_empty()
            {
                return Err(format!("{} layout `{id}` text must not be empty", path.display()));
            }
            let has_selector = !all_components.is_empty()
                || !any_components.is_empty()
                || !path_folders.is_empty()
                || !any_segment_names.is_empty()
                || file_prefix.is_some()
                || file_suffix.is_some();
            if !has_selector
            {
                return Err(format!("{} layout `{id}` declares no selector", path.display()));
            }
            layouts.push(LayoutRuleSpec {
                id,
                all_components,
                any_components,
                path_folders,
                any_segment_names,
                file_prefix,
                file_suffix,
                numeric_rest_after_prefix,
                text,
            });
        }
    }
    let mut source_hints = Vec::new();
    let mut source_hint_targets: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = root.get("source_hint")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!(
                "{} field `source_hint` must be an array of tables",
                path.display()
            ));
        };
        for entry in entries
        {
            let Some(hint) = entry.as_table() else
            {
                return Err(format!(
                    "{} source_hint entries must be tables",
                    path.display()
                ));
            };
            let target = required_text(hint, "target")?
                .trim()
                .replace('\\', "/")
                .to_ascii_lowercase();
            if target.is_empty()
            {
                return Err(format!(
                    "{} source_hint target must not be empty",
                    path.display()
                ));
            }
            let mut extensions = Vec::new();
            for extension in optional_string_list(hint, "extensions")?
            {
                let trimmed = extension.trim().trim_start_matches('.').to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` extension must not be empty",
                        path.display()
                    ));
                }
                extensions.push(trimmed);
            }
            let mut names = Vec::new();
            for name in optional_string_list(hint, "names")?
            {
                let trimmed = name.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` name must not be empty",
                        path.display()
                    ));
                }
                names.push(trimmed);
            }
            let mut mirror_folders = Vec::new();
            for folder in optional_string_list(hint, "mirror_folders")?
            {
                validate_folder_name("source hint mirror folder", &folder)?;
                mirror_folders.push(folder.to_ascii_lowercase());
            }
            let mut mention_phrases = Vec::new();
            for phrase in optional_string_list(hint, "mention_phrases")?
            {
                let trimmed = phrase.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` mention phrase must not be empty",
                        path.display()
                    ));
                }
                mention_phrases.push(trimmed);
            }
            if extensions.is_empty()
                && names.is_empty()
                && mirror_folders.is_empty()
                && mention_phrases.is_empty()
            {
                return Err(format!(
                    "{} source_hint `{target}` declares no extensions, names, mirror folders or mention phrases",
                    path.display()
                ));
            }
            if !source_hint_targets.insert(target.clone())
            {
                return Err(format!(
                    "{} source_hint target `{target}` is declared more than once",
                    path.display()
                ));
            }
            source_hints.push(SourceHintSpec {
                target,
                extensions,
                names,
                mirror_folders,
                mention_phrases,
            });
        }
    }
    if loader_names.is_empty()
        && loader_veto_phrases.is_empty()
        && loader_free_phrases.is_empty()
        && optional_phrases.is_empty()
        && runtime_steps.is_empty()
        && layouts.is_empty()
        && source_hints.is_empty()
    {
        return Err(format!(
            "{} readme capability declares no loader vocabulary, instruction phrases, runtime steps, layouts or source hints",
            path.display()
        ));
    }
    return Ok(ReadmeSpec {
        loader_names,
        loader_veto_phrases,
        loader_free_phrases,
        optional_phrases,
        runtime_steps,
        layouts,
        source_hints,
    });
}
