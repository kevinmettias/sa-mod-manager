//! Package folders and files a line names without quotes, and the folder a listed asset name refers to.

use super::{ReadmeInstruction, ReadmeLineContext, PackageEntry, ReadmeAction, normalize_path, MultiSource, is_documentation_path, has_name_mention, has_named_file_in_folder, file_name, MATCH_MIN_ITEMS, name_words, source_parent};

/// "Put bmyst.dff and bmyst.txd in gta3.img" names two package files, but a
/// step whose target the list reader cannot place falls back to one
/// instruction for its first file, and the plan narrowed the install to that
/// file: the model went in without its texture. Every other file the line
/// names gets the same placement.
pub(in crate::planning::analysis) fn with_other_named_files(
    instruction: ReadmeInstruction,
    context: &ReadmeLineContext,
    entries: &[PackageEntry],
) -> Vec<ReadmeInstruction>
{
    let source = instruction.source.clone().unwrap_or_default();
    let is_file_copy = matches!(instruction.action, ReadmeAction::Copy)
        && instruction.target.is_some()
        && entries
            .iter()
            .any(|entry| !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case(&source));
    if !is_file_copy
    {
        return vec![instruction];
    }
    let others: Vec<String> = package_sources_named_in_line(entries, &context.normalized)
        .into_iter()
        .filter_map(|named| match named
        {
            MultiSource::File(path) => Some(path),
            MultiSource::Folder(_) => None,
        })
        .filter(|path| !path.eq_ignore_ascii_case(&source))
        .collect();
    let mut instructions = Vec::with_capacity(others.len().saturating_add(1));
    for path in others
    {
        instructions.push(ReadmeInstruction {
            source_readme: instruction.source_readme.clone(),
            line_number: instruction.line_number,
            action: instruction.action,
            source: Some(path),
            target: instruction.target.clone(),
            confidence: instruction.confidence,
            text: instruction.text.clone(),
            normalized_text: instruction.normalized_text.clone(),
            confidence_reasons: instruction.confidence_reasons.clone(),
        });
    }
    instructions.insert(0, instruction);
    return instructions;
}

/// Package sources a cumulative install sentence names without quotes: a
/// root-level file, or the folder an entry lives in. Documentation is never an
/// install source. A folder named only as the prefix of a mentioned file
/// ("skygfx.asi" mentions the SkyGfx folder's words) was not named separately.
pub(in crate::planning::analysis) fn package_sources_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<MultiSource>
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
pub(in crate::planning::analysis) fn is_origin_of_named_folder(line: &str, folder: &str, items: &[MultiSource], entries: &[PackageEntry]) -> bool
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
pub(in crate::planning::analysis) const ORIGIN_LEADS: [&str; 4] = ["from ", "from the ", "out of ", "out of the "];

/// The folder inside `source` that mirrors `target`, when the line names a
/// package file there: a wrapper whose `common/data/handling.dat` the line
/// sends to `common/data` is copied from its own `common/data`.
pub(in crate::planning::analysis) fn mirrored_destination_source(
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
        if !mirrors
        {
            return None;
        }
        let end = prefix.len().checked_add(folder.len())?;
        return file.get(..end).map(str::to_string);
    });
}

pub(in crate::planning::analysis) fn package_files_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| !is_documentation_path(path))
        .filter(|path| has_name_mention(line, file_name(path)))
        .collect();
}

pub(in crate::planning::analysis) fn push_named_folder(items: &mut Vec<MultiSource>, name: String)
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

pub(in crate::planning::analysis) fn push_named_file(items: &mut Vec<MultiSource>, path: String)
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
pub(in crate::planning::analysis) fn listed_folder_source(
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
    let Some((group, length, first)) = matches.first() else
    {
        return None;
    };
    if matches.iter().any(|(other_group, other_length, other)| {
        return other_group == group && other_length == length && other != first;
    })
    {
        return None;
    }
    return Some(first.clone());
}
