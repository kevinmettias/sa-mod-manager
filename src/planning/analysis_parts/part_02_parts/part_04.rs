
fn combined_readme_context(context: ReadmeContextParts<'_>) -> String
{
    let line = context.line;
    let paragraph = context.paragraph;
    let section = context.section;
    let mut parts = Vec::new();
    if let Some(section) = section
    {
        parts.push(section.as_str());
    }
    if !paragraph.is_empty()
    {
        parts.push(paragraph);
    }
    if !parts.contains(&line)
    {
        parts.push(line);
    }
    return parts.join(" ");
}

fn readme_instruction(
    context: &ReadmeInstructionContext<'_>,
    draft: ReadmeInstructionDraft,
) -> ReadmeInstruction
{
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: draft.action,
        source: draft.source,
        target: draft.target,
        confidence: draft.confidence.value,
        text: context.text.to_string(),
        normalized_text: context.normalized_text.to_string(),
        confidence_reasons: draft.confidence.reasons,
    };
}

/// A list item under a paragraph that declares incompatibilities. The item
/// names the thing, the paragraph states the rule, so the evidence carries
/// both: `* Nude Mod` alone reads as an accusation the author never wrote.
fn inherited_conflict_instruction(
    context: &ReadmeInstructionContext<'_>,
    clause: Option<&str>,
) -> ReadmeInstruction
{
    let item = context.text.trim();
    let text = match clause
    {
        Some(clause) if !clause.is_empty() => format!("{item} — {clause}"),
        _ => item.to_string(),
    };
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: ReadmeAction::Conflict,
        source: None,
        target: None,
        confidence: CLEO_TEXT_CONFIDENCE,
        normalized_text: text.to_ascii_lowercase(),
        text,
        confidence_reasons: vec!["incompatibility inherited from the paragraph".to_string()],
    };
}

/// The plugin stem a config belongs to. Exact stems win; otherwise a plugin
/// whose stem extends the config stem at a word boundary counts, so
/// `Enhance ParticleTXD.ini` follows
/// `Enhance ParticleTXD (Junior_Djjr).cs`.
fn matching_plugin_stem(plugin_stems: &BTreeSet<String>, stem: &str) -> Option<String>
{
    if plugin_stems.contains(stem)
    {
        return Some(stem.to_string());
    }
    for plugin in plugin_stems
    {
        let Some(rest) = plugin.strip_prefix(stem) else {
            continue;
        };
        if rest.starts_with([' ', '(', '-', '_'])
        {
            return Some(plugin.clone());
        }
    }
    return None;
}

/// Config extensions a plugin may ship beside it. What binds a config to its
/// plugin is the shared stem; the container format is incidental (a patch may
/// use `.ini`, `.toml`, `.json`, `.yaml` or `.xml`), so any known config
/// format counts.
const PLUGIN_CONFIG_EXTENSIONS: [&str; 7] = ["ini", "cfg", "toml", "json", "yaml", "yml", "xml"];

pub(crate) fn plugin_config_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    if !PLUGIN_CONFIG_EXTENSIONS.contains(&extension)
    {
        return None;
    }
    return Some(stem);
}

pub(crate) fn plugin_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    return if matches!(extension, "asi" | "dll" | "cs" | "cleo")
    {
        Some(stem)
    }
    else
    {
        None
    };
}

/// The package file a quoted file name refers to, preferring a file that
/// already sits under the instruction's target (the same file name can exist
/// in TBoGT/ and TLAD/), then the shallowest match.
fn quoted_file_source(report: &PackageReport, line: &str, target: Option<&str>) -> Option<String>
{
    let names = quoted_file_names_in_text(line);
    if names.is_empty()
    {
        return None;
    }
    let target = target.map(|target| normalize_path(target).to_ascii_lowercase());
    let under_target = |path: &str| {
        let Some(target) = target.as_deref() else
        {
            return false;
        };
        return path
            .to_ascii_lowercase()
            .contains(&format!("/{target}/"));
    };
    let mut matches = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| names.contains(&file_name(&path.to_ascii_lowercase()).to_string()))
        .collect::<Vec<_>>();
    matches.sort_by(|left, right| {
        under_target(right)
            .cmp(&under_target(left))
            .then_with(|| left.len().cmp(&right.len()))
            .then_with(|| left.cmp(right))
    });
    return matches.into_iter().next();
}

/// The first quoted installer-package file the line names. Package names can
/// contain spaces ("Tunnel Light Fix for patch 7,8 and EFLC.oiv"), so this
/// reads whole quoted spans rather than the bare-file scanner.
fn installer_package_named_in_text(line: &str, adapter: GameAdapterId) -> Option<String>
{
    return quoted_spans_in_text(line)
        .into_iter()
        .chain(line.split_whitespace().map(str::to_string))
        .find(|span| crate::planning::readme_prose::is_installer_name(span, adapter));
}

fn quoted_spans_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    return quoted_span_ranges(text)
        .into_iter()
        .map(|range| span_text(&characters, range))
        .filter(|name| !name.is_empty())
        .collect();
}

/// Every quoted name the sentence presents as a source: quoted spans whose
/// preceding words are not a destination preposition ("to \"modloader\" folder"
/// is a destination).
fn quoted_source_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let before = characters[..open.saturating_sub(1)]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// Quoted names that the sentence presents as folders ("the 'X' folder"),
/// skipping a name right after a destination preposition ("to \"modloader\"
/// folder").
fn quoted_folder_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let following = characters[(close + 1).min(characters.len())..]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let following = following.trim_start();
        let names_a_folder = following.starts_with("folder") || following.starts_with("directory");
        let before = characters[..open.saturating_sub(1)]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if !names_a_folder || is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// The package folder a quoted name refers to. A quoted path
/// ("Speedo/Extras") names the folder its last component names, inside
/// folders its other components name, wherever the package wraps it.
fn quoted_folder_source(name: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let components = path_component_words(name);
    let (folder, parents) = components.split_last()?;
    let inside_parents = candidates
        .iter()
        .filter(|candidate| {
            let candidate_components = path_component_words(candidate);
            return candidate_components
                .split_last()
                .is_some_and(|(_, candidate_parents)| candidate_parents.ends_with(parents));
        })
        .cloned()
        .collect::<Vec<_>>();
    return listed_folder_source(folder, &inside_parents, document_folder);
}

/// Each component of a path, reduced to its words; empty components dropped.
fn path_component_words(path: &str) -> Vec<String>
{
    return path
        .to_ascii_lowercase()
        .replace('\\', "/")
        .split('/')
        .map(name_words)
        .filter(|words| !words.is_empty())
        .collect();
}

/// Words that introduce where an instruction's content goes, in English and
/// in the Portuguese and Spanish whose install verbs the parser also reads
/// ("para a pasta do jogo", "en la carpeta del juego"). Narrower than
/// [`DESTINATION`]: "in" and "at" as often say where it comes from, and the
/// short words that are also English ("a", "no", "do") are left out.
const DESTINATION_MARKERS: [&str; 7] = ["to", "into", "para", "na", "em", "dentro", "en"];

/// The package folder an instruction's own line names as its payload, read
/// before the line says where the content goes ("copy the modloader folder |
/// to your GTA SA directory"), so a destination the package also ships ("to
/// the CLEO folder") is not taken for the payload.
fn line_named_source(line: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let payload = line_payload(line);
    return infer_source_from_line(payload, candidates, document_folder);
}

/// The runtime a step into the game folder installs, when the step names one
/// as its object ("install Ultimate ASI Loader | into your game folder") and
/// the package does not ship it: a prerequisite, not a copy of the package.
fn runtime_step_requirement(line: &str, target: Option<&str>, entries: &[PackageEntry]) -> Option<&'static str>
{
    if target != Some(".")
    {
        return None;
    }
    let object = line_payload(line);
    let runtime = RUNTIME_STEPS
        .iter()
        .find(|runtime| runtime.names.iter().any(|name| object.contains(name)))?;
    let shipped = entries.iter().any(|entry| {
        let name = file_name(&entry.path);
        return !entry.is_dir && runtime.files.iter().any(|file| name.eq_ignore_ascii_case(file));
    });
    if shipped
    {
        return None;
    }
    return Some(runtime.label);
}

/// A runtime a readme may tell the user to install first: how a step names
/// it, and the files that ship it.
struct RuntimeStep
{
    label: &'static str,
    names: &'static [&'static str],
    files: &'static [&'static str],
}

const RUNTIME_STEPS: [RuntimeStep; 5] = [
    RuntimeStep {
        label: "ASI Loader",
        names: &["asi loader", "asiloader"],
        files: &["dinput8.dll", "vorbisFile.dll", "vorbisHooked.dll", "version.dll", "winmm.dll", "dsound.dll"],
    },
    RuntimeStep { label: "CLEO", names: &["cleo"], files: &["CLEO.asi"] },
    RuntimeStep { label: "Mod Loader", names: &["modloader", "mod loader"], files: &["modloader.asi"] },
    RuntimeStep { label: "SilentPatch", names: &["silentpatch", "silent patch"], files: &["SilentPatchSA.asi"] },
    RuntimeStep { label: "ScriptHook", names: &["scripthook", "script hook"], files: &["ScriptHookV.dll", "ScriptHook.dll"] },
];


/// The destination an instruction's own line states ("… to your GTA SA
/// directory"), when it states one. A line naming only where its content
/// comes from ("Copy the files from the data folder") states none, and its
/// destination is read from the lines around it.
fn line_stated_target(
    line: &str,
    source: Option<&str>,
    aliases: &[String],
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    let names_destination = DESTINATION_MARKERS.iter().any(|needle| has_line_token(LineNeedle { line, needle }));
    if !names_destination
    {
        return None;
    }
    return infer_target_from_line(line, source, aliases, adapter);
}

/// The words of an instruction before it says where its content goes: the
/// whole line when it names no destination.
fn line_payload(line: &str) -> &str
{
    let destination = DESTINATION_MARKERS
        .iter()
        .filter_map(|word| {
            let needle = format!(" {word} ");
            return line.find(&needle);
        })
        .min();
    return destination.map_or(line, |position| &line[..position]);
}

fn is_quote_character(character: char) -> bool
{
    return matches!(
        character,
        '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'
    );
}

const DESTINATION: [&str; 6] = ["to", "into", "in", "at", "inside", "within"];
fn is_after_destination_preposition(before: &str) -> bool
{
    // "to \"modloader\"" and "to your \"modloader\"" both name a destination;
    // a possessive or article may sit between the preposition and the name.
    let words: Vec<&str> = before.split_whitespace().collect();
    return words.iter().rev().take(MATCH_LAST_WORDS).any(|word| DESTINATION.contains(word));
}

/// Character ranges of each quoted span, between its quote characters.
fn quoted_span_ranges(text: &str) -> Vec<(usize, usize)>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < characters.len()
    {
        if !is_quote_character(characters[index])
        {
            index += 1;
            continue;
        }
        let quote = characters[index];
        let open = index;
        index += 1;
        let mut close = None;
        while index < characters.len()
        {
            if characters[index] == quote
            {
                close = Some(index);
                break;
            }
            index += 1;
        }
        let Some(close) = close else {
            return ranges;
        };
        ranges.push((open + 1, close));
        index = close + 1;
    }
    return ranges;
}

fn span_text(characters: &[char], range: (usize, usize)) -> String
{
    return characters[range.0..range.1]
        .iter()
        .collect::<String>()
        .trim()
        .to_string();
}
