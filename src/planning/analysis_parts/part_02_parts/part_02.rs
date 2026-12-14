
fn readme_multi_folder_instructions(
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
    for folder in asset_folders_named_in_line(lower)
    {
        push_named_folder(&mut items, folder.to_string());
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
        if words == "cleo" || words == "modloader"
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
    let inherited = multi_folder_target(&local_context, inputs.game_root_aliases, inputs.adapter);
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
fn push_package_folders(candidates: &mut Vec<String>, entries: &[PackageEntry])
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
fn package_file_for_name(entries: &[PackageEntry], name: &str) -> Option<String>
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
    return matches.into_iter().next();
}

/// Package sources a cumulative install sentence names without quotes: a
/// root-level file, or the folder an entry lives in. Documentation is never an
/// install source. A folder named only as the prefix of a mentioned file
/// ("skygfx.asi" mentions the SkyGfx folder's words) was not named separately.
fn package_sources_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<MultiSource>
{
    let files = package_files_named_in_line(entries, line);
    let mut named: Vec<MultiSource> = Vec::new();
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        if is_documentation_path(&path)
        {
            continue;
        }
        match path.split_once('/')
        {
            Some((folder, _rest)) =>
            {
                if !has_name_mention(line, folder) || has_named_file_in_folder(folder, &files)
                {
                    continue;
                }
                push_named_folder(&mut named, folder.to_string());
            }
            None =>
            {
                if !entry.is_dir && has_name_mention(line, &path)
                {
                    push_named_file(&mut named, path);
                }
            }
        }
    }
    // Files the line lists inside a folder ("copy X.asi and X.ini" in a `X/`
    // folder) only kept the folder from being named; the files themselves
    // were left out, so the sentence fell back to its first file and the
    // plugin's .ini was never installed. A list names two or more, each by a
    // name unique in the package; one file mentioned in passing ("drop the
    // dlc.rpf into the folder") stays part of the sentence it is in.
    let listed: Vec<&String> = files
        .iter()
        .filter(|path| path.contains('/'))
        .filter(|path| {
            let name = file_name(path);
            return files.iter().filter(|other| file_name(other).eq_ignore_ascii_case(name)).count() == 1;
        })
        .collect();
    if listed.len() >= MATCH_MIN_ITEMS
    {
        for path in listed
        {
            push_named_file(&mut named, path.clone());
        }
    }
    return named;
}

/// Whether a line names `folder` only as where another named folder comes
/// from ("copy the models folder from Main"): the package keeps that other
/// folder inside it, so it is the container of a source, not one itself.
fn is_origin_of_named_folder(line: &str, folder: &str, items: &[MultiSource], entries: &[PackageEntry]) -> bool
{
    let words = name_words(&folder.to_ascii_lowercase());
    let names_origin = ORIGIN_LEADS.iter().any(|lead| {
        let phrase = format!("{lead}{words}");
        return line.match_indices(&phrase).any(|(start, _)| {
            let after = line.get(start.saturating_add(phrase.len())..).and_then(|rest| rest.chars().next());
            return after.is_none_or(|character| character == ' ');
        });
    });
    if !names_origin
    {
        return false;
    }
    let container = format!("{}/", folder.to_ascii_lowercase());
    return items.iter().any(|item| {
        let MultiSource::Folder(other) = item else {
            return false;
        };
        let inner = format!("/{}/", other.to_ascii_lowercase());
        return other != folder
            && entries.iter().any(|entry| {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                return path.starts_with(&container) && path.contains(&inner);
            });
    });
}

/// The words a line uses to say where named content comes from.
const ORIGIN_LEADS: [&str; 4] = ["from ", "from the ", "out of ", "out of the "];

/// Package files the line names by file name, at any depth.
fn multi_folder_target(line: &str, aliases: &[String], adapter: Option<GameAdapterId>) -> MultiFolderTarget
{
    // "Extract the CLEO and modloader folders to your GTA SA folder": both
    // loader words are sources, and the sentence states the game folder. The
    // explicit destination wins over a loader word that merely names a source.
    if has_install_folder_name(line, aliases)
    {
        return MultiFolderTarget::KeepFolderName;
    }
    if has_sa_modloader_name(line, adapter)
    {
        return MultiFolderTarget::Named("modloader".to_string());
    }
    if has_cleo_mention(line)
    {
        return MultiFolderTarget::Named("CLEO".to_string());
    }
    if has_scripts_folder_mention(line)
    {
        return MultiFolderTarget::Named("scripts".to_string());
    }
    return MultiFolderTarget::Unknown;
}

/// Where one named source goes: a folder keeps its authored name under the
/// destination root, a file goes to the destination root itself. A source that
/// does not resolve aborts the whole sentence rather than applying a partial
/// plan.
fn multi_source_placement(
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

fn multi_folder_placement(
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

fn multi_file_placement(path: &str, inherited: &MultiFolderTarget) -> Option<(String, String)>
{
    let target = multi_placement_target(inherited, ".")?;
    return Some((path.to_string(), target));
}

/// An instruction kept for human review: it names something the parser cannot
/// place safely, so no source or destination is claimed.
fn review_only_instruction(
    context: &ReadmeInstructionContext<'_>,
    reason: String,
) -> ReadmeInstruction
{
    return readme_instruction(
        context,
        ReadmeInstructionDraft {
            action: ReadmeAction::Copy,
            source: None,
            target: None,
            confidence: ConfidenceScore {
                value: crate::settings::readme_review_confidence(),
                reasons: vec![reason],
            },
        },
    );
}

/// The folder inside `source` that mirrors `target`, when the line names a
/// package file there: a wrapper whose `common/data/handling.dat` the line
/// sends to `common/data` is copied from its own `common/data`.
fn mirrored_destination_source(
    entries: &[PackageEntry],
    line: &str,
    source: Option<&str>,
    target: Option<&str>,
) -> Option<String>
{
    let (source, target) = (source?, target?);
    let prefix = format!("{}/", normalize_path(source).to_ascii_lowercase());
    let target = normalize_path(target).to_ascii_lowercase();
    return package_files_named_in_line(entries, line).iter().find_map(|file| {
        let lower = file.to_ascii_lowercase();
        let relative = lower.strip_prefix(&prefix)?;
        let (folder, _) = relative.rsplit_once('/')?;
        let mirrors = target == folder || target.ends_with(&format!("/{folder}"));
        return mirrors.then(|| file[..prefix.len() + folder.len()].to_string());
    });
}

fn package_files_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| !is_documentation_path(path))
        .filter(|path| has_name_mention(line, file_name(path)))
        .collect();
}

fn multi_placement_target(inherited: &MultiFolderTarget, keep_name: &str) -> Option<String>
{
    return match inherited
    {
        MultiFolderTarget::Named(target) => Some(target.clone()),
        MultiFolderTarget::KeepFolderName => Some(keep_name.to_string()),
        MultiFolderTarget::Unknown => None,
    };
}

fn push_named_folder(items: &mut Vec<MultiSource>, name: String)
{
    let duplicate = items.iter().any(|item| match item
    {
        MultiSource::Folder(existing) => existing.eq_ignore_ascii_case(&name),
        MultiSource::File(_) => false,
    });
    if !duplicate
    {
        items.push(MultiSource::Folder(name));
    }
}

fn push_named_file(items: &mut Vec<MultiSource>, path: String)
{
    let duplicate = items.iter().any(|item| match item
    {
        MultiSource::File(existing) => existing.eq_ignore_ascii_case(&path),
        MultiSource::Folder(_) => false,
    });
    if !duplicate
    {
        items.push(MultiSource::File(path));
    }
}

/// The package folder a listed asset name refers to, preferring the folder
/// beside the readme and then the shallowest match.
fn listed_folder_source(
    folder: &str,
    candidates: &[String],
    document_folder: &str,
) -> Option<String>
{
    let mut matches = candidates
        .iter()
        .filter(|candidate| {
            let lower = candidate.to_ascii_lowercase().replace('\\', "/");
            return name_words(file_name(&lower)) == folder;
        })
        .map(|candidate| {
            return (
                source_parent(candidate) != document_folder,
                candidate.len(),
                candidate.clone(),
            );
        })
        .collect::<Vec<_>>();
    matches.sort_by(|(left_group, left_len, left_path), (right_group, right_len, right_path)| {
        left_group
            .cmp(right_group)
            .then_with(|| left_len.cmp(right_len))
            .then_with(|| left_path.cmp(right_path))
    });
    return matches.into_iter().next().map(|(_, _, candidate)| candidate);
}
