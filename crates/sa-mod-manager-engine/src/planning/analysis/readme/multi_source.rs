//! Sentences naming several asset folders or files at once, expanded into one instruction per source.

use super::{InstallRootWords, ReadmeDocument, ReadmeLineContext, ReadmeLineInputs, PackageEntry, ReadmeInstruction, has_install_verb, has_alternative_list_instruction, readme_folder, asset_folders_named_in_line, push_named_folder, quoted_source_names_in_text, push_named_file, name_words, listed_folder_source, package_sources_named_in_line, is_origin_of_named_folder, readme_local_context, ReadmeInstructionContext, copy_instruction_score, CopyInstructionScoreInput, readme_instruction, ReadmeInstructionDraft, ReadmeAction, normalize_path, file_name, has_install_folder_name, has_script_folder_mention, folder_word_mentioned};

/// Matching heuristics shared by the analysis parts.
pub(in crate::planning::analysis) const MATCH_MIN_ITEMS: usize = 2;

pub(in crate::planning::analysis) enum MultiFolderTarget
{
    /// The sentence names one destination for every folder (`modloader`).
    Named(String),
    /// The sentence says the game folder: each source keeps its own name.
    KeepFolderName,
    /// No destination could be read from the sentence.
    Unknown,
}

/// Expand a sentence that names several asset folders ("Drag and drop
/// models,anim,data folders into your GTA SA directory") into one copy
/// instruction per folder. All named folders must resolve to package sources;
/// otherwise the caller keeps a single review-only instruction rather than
/// applying a partial plan.
/// One item a multi-source sentence names. Asset/loader folders keep the name
/// the author gave them; a named file goes to the destination root itself.
pub(in crate::planning::analysis) enum MultiSource
{
    Folder(String),
    File(String),
}

pub(in crate::planning::analysis) fn readme_multi_folder_instructions(
    document: &ReadmeDocument,
    context: &ReadmeLineContext,
    inputs: &ReadmeLineInputs<'_>,
    entries: &[PackageEntry],
) -> Vec<ReadmeInstruction>
{
    let lower = context.normalized.as_str();
    if !has_install_verb(lower) || has_alternative_list_instruction(context.original.trim())
    {
        return Vec::new();
    }
    let document_folder = readme_folder(&document.path);
    // A named source resolves against the package tree, not only against the
    // detector's candidates: a folder the detector leaves alone (a menu's data
    // folder) is still a real source the sentence can place.
    let mut candidates = inputs.source_candidates.to_vec();
    push_package_folders(&mut candidates, entries);
    let mut items: Vec<MultiSource> = Vec::new();
    for folder in asset_folders_named_in_line(inputs.game_context, lower)
    {
        push_named_folder(&mut items, folder);
    }
    // A cumulative "and" list can also name arbitrary paths: "Place Menyoo.asi
    // and menyooStuff (and any other important-looking files) in the GTA V
    // directory." A quoted name is a file when the package stores that path,
    // otherwise a folder when the package has one with that name.
    for quoted in quoted_source_names_in_text(context.original.trim())
    {
        if let Some(file) = package_file_for_name(entries, &quoted)
        {
            push_named_file(&mut items, file);
            continue;
        }
        let words = name_words(&quoted.to_ascii_lowercase());
        if crate::declared_names::is_script_folder_word(&words)
            || crate::declared_names::is_loader_folder_word(&words)
            || inputs.game_context.readme_loader_named(&words)
        {
            push_named_folder(&mut items, words);
            continue;
        }
        if listed_folder_source(&words, &candidates, &document_folder).is_some()
        {
            push_named_folder(&mut items, quoted);
        }
    }
    for source in package_sources_named_in_line(entries, lower)
    {
        match source
        {
            MultiSource::Folder(name) => push_named_folder(&mut items, name),
            MultiSource::File(path) => push_named_file(&mut items, path),
        }
    }
    // "Copy the models folder from Main": the folder another named one comes
    // from is where that source is, not a second source.
    let origins: Vec<String> = items
        .iter()
        .filter_map(|item| match item
        {
            MultiSource::Folder(name) if is_origin_of_named_folder(lower, name, &items, entries) => Some(name.clone()),
            _ => None,
        })
        .collect();
    items.retain(|item| !matches!(item, MultiSource::Folder(name) if origins.contains(name)));
    if items.len() < MATCH_MIN_ITEMS
    {
        return Vec::new();
    }
    let local_context = readme_local_context(context, lower);
    let inherited = multi_folder_target(
        &local_context,
        inputs.root_words,
        inputs.game_context,
    );
    if matches!(inherited, MultiFolderTarget::Unknown)
    {
        return Vec::new();
    }
    if let MultiFolderTarget::Named(destination) = &inherited
    {
        // The destination word is not content ("...to your modloader folder").
        let destination = name_words(&destination.to_ascii_lowercase());
        items.retain(|item| match item
        {
            MultiSource::Folder(name) =>
                name_words(&name.to_ascii_lowercase()) != destination,
            MultiSource::File(_) => true,
        });
    }
    let instruction_context = ReadmeInstructionContext {
        document,
        line_number: context.line_number,
        text: context.original.trim(),
        normalized_text: &local_context,
    };
    let mut instructions = Vec::new();
    for item in &items
    {
        let Some((source, target)) =
            multi_source_placement(item, &inherited, &candidates, &document_folder)
        else
        {
            return Vec::new();
        };
        let source_option = Some(source.clone());
        let confidence = copy_instruction_score(CopyInstructionScoreInput {
            source: &source_option,
            target: &Some(target.clone()),
            line: &local_context,
            install_verb: true,
            install_section: false,
            root_words: inputs.root_words,
        });
        let readme_instruction_value = readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Copy,
                source: Some(source),
                target: Some(target),
                confidence,
            },
        );
        instructions.push(readme_instruction_value);
    }
    return instructions;
}

/// Add every folder path the package stores to the source candidates. A named
/// folder can be a real source even when the detector makes no candidate for it
/// (a menu's data folder is not installable content by itself).
pub(in crate::planning::analysis) fn push_package_folders(candidates: &mut Vec<String>, entries: &[PackageEntry])
{
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        let Some((parent, _name)) = path.rsplit_once('/') else
        {
            continue;
        };
        if candidates
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(parent))
        {
            continue;
        }
        candidates.push(parent.to_string());
    }
}

/// The package file a quoted name refers to: the full path or its file name
/// matches, case-insensitively.
pub(in crate::planning::analysis) fn package_file_for_name(entries: &[PackageEntry], name: &str) -> Option<String>
{
    let wanted = name_words(&name.to_ascii_lowercase());
    let mut matches = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| {
            let full = name_words(&path.to_ascii_lowercase());
            let file = name_words(file_name(&path.to_ascii_lowercase()));
            return full == wanted || file == wanted;
        })
        .collect::<Vec<_>>();
    matches.sort();
    matches.dedup();
    if matches.len() == 1
    {
        return matches.pop();
    }
    return None;
}

/// Package files the line names by file name, at any depth.
pub(in crate::planning::analysis) fn multi_folder_target(
    line: &str,
    root_words: &InstallRootWords,
    game_context: &crate::game::GameContext,
) -> MultiFolderTarget
{
    // "Extract the CLEO and modloader folders to your GTA SA folder": both
    // loader words are sources, and the sentence states the game folder. The
    // explicit destination wins over a loader word that merely names a source.
    if has_install_folder_name(line, root_words)
    {
        return MultiFolderTarget::KeepFolderName;
    }
    let readme_target = |role: &str| -> Option<String> {
        let spec = game_context.placement_spec()?;
        let key = spec.readme_target_roles.get(role)?;
        return spec.readme_targets.get(key).cloned();
    };
    if game_context.readme_loader_named(line)
        && let Some(target) = readme_target("loader")
    {
        return MultiFolderTarget::Named(target);
    }
    if has_script_folder_mention(line)
        && let Some(target) = readme_target("script")
    {
        return MultiFolderTarget::Named(target);
    }
    if let Some(target) = readme_target("scripts")
        && folder_word_mentioned(line, &target)
    {
        return MultiFolderTarget::Named(target);
    }
    return MultiFolderTarget::Unknown;
}

/// Where one named source goes: a folder keeps its authored name under the
/// destination root, a file goes to the destination root itself. A source that
/// does not resolve aborts the whole sentence rather than applying a partial
/// plan.
pub(in crate::planning::analysis) fn multi_source_placement(
    item: &MultiSource,
    inherited: &MultiFolderTarget,
    candidates: &[String],
    document_folder: &str,
) -> Option<(String, String)>
{
    return match item
    {
        MultiSource::Folder(name) =>
        {
            multi_folder_placement(name, inherited, candidates, document_folder)
        }
        MultiSource::File(path) => multi_file_placement(path, inherited),
    };
}

pub(in crate::planning::analysis) fn multi_folder_placement(
    name: &str,
    inherited: &MultiFolderTarget,
    candidates: &[String],
    document_folder: &str,
) -> Option<(String, String)>
{
    let words = name_words(&name.to_ascii_lowercase());
    let source = listed_folder_source(&words, candidates, document_folder)?;
    let target = multi_placement_target(inherited, name)?;
    return Some((source, target));
}

pub(in crate::planning::analysis) fn multi_file_placement(path: &str, inherited: &MultiFolderTarget) -> Option<(String, String)>
{
    let target = multi_placement_target(inherited, ".")?;
    return Some((path.to_string(), target));
}

pub(in crate::planning::analysis) fn multi_placement_target(inherited: &MultiFolderTarget, keep_name: &str) -> Option<String>
{
    return match inherited
    {
        MultiFolderTarget::Named(target) => Some(target.clone()),
        MultiFolderTarget::KeepFolderName => Some(keep_name.to_string()),
        MultiFolderTarget::Unknown => None,
    };
}
