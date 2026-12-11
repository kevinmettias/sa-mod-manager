/// Matching heuristics shared by the analysis parts.
const MATCH_MIN_ITEMS: usize = 2;
const MATCH_MIN_FOLDERS: usize = 2;
const MATCH_CONFIDENCE_STEP: f32 = 0.01;
const MATCH_LAST_WORDS: usize = 2;

fn add_language_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for document in &report.readme_documents
    {
        let normalized = normalize_readme_line(&document.text);
        for (language, confidence) in detected_language_packs(&normalized)
        {
            let insight = readme_insight!(
                ReadmeInsightKind::Language,
                format!("{language} keyword pack"),
                format!(
                    "detected {language} install keywords; deterministic multilingual rules were applied"
                ),
                ReadmeInsightMeta {
                    source_readme: &document.path,
                    line_number: 0,
                    evidence: "",
                    confidence,
                    rule_id: &format!("language.{language}"),
                },
            );
            insights.push(insight);
        }
    }
}

struct ReadmeInsightText
{
    title: String,
    detail: String,
}

struct ReadmeInsightMeta<'a>
{
    source_readme: &'a str,
    line_number: usize,
    evidence: &'a str,
    confidence: f32,
    rule_id: &'a str,
}

fn detected_language_packs(text: &str) -> Vec<(&'static str, f32)>
{
    let packs = [
        (
            "spanish",
            [
                "copiar",
                "copia",
                "carpeta del juego",
                "directorio del juego",
                "instalar",
            ],
        ),
        (
            "portuguese",
            [
                "copie",
                "copiar",
                "pasta do jogo",
                "diretorio do jogo",
                "instalar",
            ],
        ),
        (
            "polish",
            [
                "skopiuj",
                "folderu gry",
                "katalogu gry",
                "instalacja",
                "wymaga",
            ],
        ),
        (
            "russian-translit",
            [
                "skopiruyte",
                "papku s igroy",
                "papka igry",
                "ustanovka",
                "trebuetsya",
            ],
        ),
    ];
    return packs
        .iter()
        .filter_map(|(language, words)| {
            let hits = words.iter().filter(|word| text.contains(**word)).count();
            if hits >= LANGUAGE_PACK_MIN_HITS
            {
                Some((
                    *language,
                    (LANGUAGE_PACK_BASE_CONFIDENCE + (hits as f32 * LANGUAGE_PACK_HIT_CONFIDENCE))
                        .min(LANGUAGE_PACK_MAX_CONFIDENCE),
                ))
            }
            else
            {
                None
            }
        })
        .collect();
}
fn build_readme_insight(
    kind: ReadmeInsightKind,
    text: ReadmeInsightText,
    meta: ReadmeInsightMeta<'_>,
) -> ReadmeInsight
{
    return ReadmeInsight {
        kind,
        title: text.title,
        detail: text.detail,
        source_readme: meta.source_readme.to_string(),
        line_number: meta.line_number,
        evidence: meta.evidence.to_string(),
        confidence: meta.confidence,
        rule_id: meta.rule_id.to_string(),
    };
}

fn detected_layout_templates(report: &PackageReport) -> Vec<String>
{
    let mut layouts = Vec::new();
    let has = |component| report.component_paths.contains(&component);
    if has(Component::ModLoaderContent)
        && (has(Component::Data)
            || has(Component::Models)
            || has(Component::Text)
            || has(Component::Anim)
            || has(Component::Audio))
    {
        layouts.push(
            "modloader mirror: package has game-folder structure suitable for modloader"
                .to_string(),
        );
    }
    if has(Component::Cleo) || has(Component::CleoText) || has(Component::CleoPlugin)
    {
        layouts.push("CLEO package: .cs/.cs4/.cs3 → CLEO/, .cleo plugins → CLEO/cleo_plugins/, .fxt → CLEO/cleo_text/".to_string());
    }
    if has(Component::Asi)
    {
        layouts.push("ASI root package: .asi/.dll/.ini payload likely belongs in the game root or ASI-supported modloader folder".to_string());
    }
    if has(Component::ImgReplacement)
    {
        layouts.push("gta3.img payload: loose .dff/.txd/.col files should be isolated under modloader/<mod>/gta3.img".to_string());
    }
    if has(Component::Text)
    {
        layouts
            .push("language/text package: .gxt or text assets map to the text folder".to_string());
    }
    if report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        path.contains("/data/")
            || path.contains("/models/")
            || path.contains("/text/")
            || path.contains("/anim/")
            || path.contains("/audio/")
    })
    {
        layouts.push("root mirror: archive contains direct game-folder names".to_string());
    }
    // std.stream layout requirements ModLoader enforces by folder name.
    if report
        .entries
        .iter()
        .any(|entry| is_streaming_nodes(&normalize_path(&entry.path)))
    {
        layouts.push("streaming nodes: nodesN.dat load only inside an *.img folder — place under modloader/<mod>/gta3.img/".to_string());
    }
    if report.entries.iter().any(|entry| {
        let lower = normalize_path(&entry.path).to_ascii_lowercase();
        lower
            .split('/')
            .any(|seg| seg == "player.img" || seg == "player_img")
    })
    {
        layouts.push("clothing: new clothes must sit in a folder named player.img — modloader/<mod>/player.img/".to_string());
    }
    layouts.sort();
    layouts.dedup();
    return layouts;
}

/// A `nodes<N>.dat` path-streaming file (nodes0.dat … nodes63.dat), which
/// ModLoader's std.stream only loads from inside an `*.img` folder.
fn is_streaming_nodes(path: &str) -> bool
{
    let name = file_name(&path.to_ascii_lowercase()).to_string();
    let Some(stem) = name.strip_suffix(".dat") else {
        return false;
    };
    let Some(digits) = stem.strip_prefix("nodes") else {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}

struct ReadmeLineContext
{
    line_number: usize,
    original: String,
    normalized: String,
    paragraph: String,
    paragraph_original: String,
    section: Option<String>,
    /// The next non-empty line when this one trails off with a connector
    /// ("copy the folder to", "go to :"), so a path on the following line
    /// still completes the instruction.
    continuation: Option<String>,
    /// The game-relative folder a step header above navigated to ("Navigate to
    /// \common\data"), so a following line that says only "into the folder"
    /// still has a destination.
    step_folder: Option<String>,
    /// The game-relative archive a step header above opened ("Open
    /// resident.rpf located in \pc\audio\Sfx"), so a following "drag & drop …
    /// into the archive" line has a destination.
    step_archive: Option<String>,
}

struct ConfidenceScore
{
    value: f32,
    reasons: Vec<String>,
}

struct ReadmeInstructionContext<'a>
{
    document: &'a ReadmeDocument,
    line_number: usize,
    text: &'a str,
    normalized_text: &'a str,
}

struct ReadmeInstructionDraft
{
    action: ReadmeAction,
    source: Option<String>,
    target: Option<String>,
    confidence: ConfidenceScore,
}

struct CopyInstructionScoreInput<'a>
{
    source: &'a Option<String>,
    target: &'a Option<String>,
    line: &'a str,
    install_verb: bool,
    install_section: bool,
}

fn readme_line_contexts(text: &str) -> Vec<ReadmeLineContext>
{
    let mut section = None;
    let mut step_folder = None;
    let mut step_archive = None;
    let mut contexts = Vec::new();
    let lines = text.lines().collect::<Vec<_>>();
    for (idx, line) in lines.iter().enumerate()
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            section = Some(normalized.clone());
            continue;
        }
        if let Some(archive) = opened_archive_destination(trimmed)
        {
            step_archive = Some(archive);
            step_folder = None;
        }
        else if let Some(folder) = navigated_folder_destination(trimmed)
        {
            step_folder = Some(folder);
            step_archive = None;
        }
        contexts.push(ReadmeLineContext {
            line_number: idx + 1,
            original: trimmed.to_string(),
            normalized,
            paragraph: readme_paragraph_context(&lines, idx),
            paragraph_original: readme_paragraph_context_original(&lines, idx),
            section: section.clone(),
            continuation: readme_line_continuation(&lines, idx),
            step_folder: step_folder.clone(),
            step_archive: step_archive.clone(),
        });
    }
    return contexts;
}

fn readme_paragraph_context(lines: &[&str], index: usize) -> String
{
    let mut start = index;
    while start > 0 && has_readme_line_paragraph_text(lines[start - 1])
    {
        start -= 1;
    }
    let mut end = index;
    while end + 1 < lines.len() && has_readme_line_paragraph_text(lines[end + 1])
    {
        end += 1;
    }
    return lines[start..=end]
        .iter()
        .map(|line| normalize_readme_line(line.trim()))
        .filter(|line| !line.is_empty() && !is_readme_section_heading(line))
        .collect::<Vec<_>>()
        .join(" ");
}

fn has_readme_line_paragraph_text(line: &str) -> bool
{
    return !line.trim().is_empty();
}

/// The next non-empty line when this line ends in a connector, so a readme that
/// wraps a path onto the following line ("copy the miura folder to" /
/// "x:\Grand Theft Auto V\update\x64\dlcpacks") still yields one instruction.
fn readme_line_continuation(lines: &[&str], index: usize) -> Option<String>
{
    let current = normalize_readme_line(lines.get(index)?.trim());
    let connector = current.ends_with(" to")
        || current.ends_with(" into")
        || current.ends_with(" in")
        || current.ends_with(" at")
        || current.ends_with(':');
    for line in lines.iter().skip(index + 1)
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        if is_readme_section_heading(&normalize_readme_line(trimmed))
        {
            return None;
        }
        // A bare download link on the next line belongs to this instruction
        // ("FIRST, use this mod and install it." / "https://…").
        if connector || crate::planning::readme_prose::is_download_link_line(trimmed)
        {
            return Some(trimmed.to_string());
        }
        return None;
    }
    return None;
}

/// The paragraph as the author wrote it (case and punctuation preserved), for
/// evidence that will be shown back to the user.
fn readme_paragraph_context_original(lines: &[&str], index: usize) -> String
{
    let mut start = index;
    while start > 0 && has_readme_line_paragraph_text(lines[start - 1])
    {
        start -= 1;
    }
    let mut end = index;
    while end + 1 < lines.len() && has_readme_line_paragraph_text(lines[end + 1])
    {
        end += 1;
    }
    return lines[start..=end]
        .iter()
        .map(|line| line.trim())
        .filter(|line| {
            !line.is_empty() && !is_readme_section_heading(&normalize_readme_line(line))
        })
        .collect::<Vec<_>>()
        .join("\n");
}

struct ReadmeLineInputs<'a>
{
    source_candidates: &'a [String],
    adapter: Option<GameAdapterId>,
    /// Readme-usable names for the game's install folder ("gta san andreas").
    game_root_aliases: &'a [String],
}

enum MultiFolderTarget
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
enum MultiSource
{
    Folder(String),
    File(String),
}

fn readme_multi_folder_instructions(
    document: &ReadmeDocument,
    context: &ReadmeLineContext,
    inputs: &ReadmeLineInputs<'_>,
    entries: &[PackageEntry],
) -> Vec<ReadmeInstruction>
{
    let lower = context.normalized.as_str();
    if !has_install_verb(lower) || instruction_lists_alternatives(context.original.trim())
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
                if !mentions_name(line, folder) || folder_holds_named_file(folder, &files)
                {
                    continue;
                }
                push_named_folder(&mut named, folder.to_string());
            }
            None =>
            {
                if !entry.is_dir && mentions_name(line, &path)
                {
                    push_named_file(&mut named, path);
                }
            }
        }
    }
    return named;
}

/// Package files the line names by file name, at any depth.
fn package_files_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| !is_documentation_path(path))
        .filter(|path| mentions_name(line, file_name(path)))
        .collect();
}

fn multi_folder_target(line: &str, aliases: &[String], adapter: Option<GameAdapterId>) -> MultiFolderTarget
{
    // "Extract the CLEO and modloader folders to your GTA SA folder": both
    // loader words are sources, and the sentence states the game folder. The
    // explicit destination wins over a loader word that merely names a source.
    if names_install_folder(line, aliases)
    {
        return MultiFolderTarget::KeepFolderName;
    }
    if names_sa_modloader(line, adapter)
    {
        return MultiFolderTarget::Named("modloader".to_string());
    }
    if has_cleo_mention(line)
    {
        return MultiFolderTarget::Named("CLEO".to_string());
    }
    return MultiFolderTarget::Unknown;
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

fn readme_instruction_from_line(
    document: &ReadmeDocument,
    context: &ReadmeLineContext,
    inputs: &ReadmeLineInputs<'_>,
    report: &PackageReport,
) -> Option<ReadmeInstruction>
{
    let trimmed = context.original.trim();
    if trimmed.is_empty()
    {
        return None;
    }
    let lower = context.normalized.as_str();
    let local_context = readme_local_context(context, lower);
    // A short block is one installation thought ("Copy the files." /
    // "Destination: CLEO folder."). A long unbroken block is a notes
    // document: a path from thirty lines away is not this sentence's
    // destination, so only the line and a wrapped continuation are read.
    let evidence_context = if context.paragraph.len() <= MAX_INSTRUCTION_PARAGRAPH_CHARS
    {
        combined_readme_context(ReadmeContextParts {
            line: lower,
            paragraph: &context.paragraph,
            section: &context.section,
        })
    }
    else
    {
        local_context.clone()
    };
    // Absolute-path targets come from the instruction line itself plus a
    // wrapped following line, never the whole paragraph: a path mention in
    // nearby prose is not this instruction's destination. The text is the
    // author's, not the normalized prose, so a file extension survives; links
    // are still stripped so a URL never becomes a target.
    let mut target_context = strip_url_words(trimmed);
    if let Some(continuation) = &context.continuation
    {
        target_context.push(' ');
        target_context.push_str(&strip_url_words(continuation));
    }
    let instruction_context = ReadmeInstructionContext {
        document,
        line_number: context.line_number,
        text: trimmed,
        normalized_text: &evidence_context,
    };
    let document_folder = readme_folder(&document.path);
    if has_generic_install_guidance(lower) || names_runnable_installer(trimmed, lower)
    {
        return None;
    }
    // A readme that names an installer package (`Tunnel Light Fix.oiv`) is
    // giving an OpenIV step. Copying the folder that holds the package would
    // install nothing the game reads and pollute the target.
    let adapter = inputs.adapter.unwrap_or(GameAdapterId::GtaSa);
    if let Some(package) = installer_package_named_in_text(trimmed, adapter)
    {
        return Some(review_only_instruction(
            &instruction_context,
            format!(
                "the readme names the installer package `{package}`; apply it with its tool, not as loose files"
            ),
        ));
    }
    if has_skip_install_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::DoNotInstall,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: EXPLICIT_CLEO_CONFIDENCE,
                    reasons: vec!["explicit do-not-install wording".to_string()],
                },
            },
        ));
    }
    let list_item = trimmed.starts_with(['-', '*', '•', '–', '—']);
    let inherited_incompatibility =
        list_item && paragraph_declares_incompatibility(&context.paragraph);
    if has_conflict_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Conflict,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: CLEO_TEXT_CONFIDENCE,
                    reasons: vec!["compatibility/conflict wording".to_string()],
                },
            },
        ));
    }
    if inherited_incompatibility
    {
        let clause = paragraph_incompatibility_clause(&context.paragraph_original);
        return Some(inherited_conflict_instruction(&instruction_context, clause.as_deref()));
    }
    if has_load_after_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::LoadAfter,
                source: None,
                target: load_after_target_from_contexts(lower, &evidence_context),
                confidence: ConfidenceScore {
                    value: ROOT_HINT_CONFIDENCE,
                    reasons: vec!["load-order wording".to_string()],
                },
            },
        ));
    }
    if has_load_before_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::LoadBefore,
                source: None,
                target: load_before_target_from_contexts(lower, &evidence_context),
                confidence: ConfidenceScore {
                    value: ROOT_HINT_CONFIDENCE,
                    reasons: vec!["load-order wording".to_string()],
                },
            },
        ));
    }
    // "if you need a trainer then copy NativeTrainer.asi as well" offers
    // optional content; "if you need help" is prose. A conditional copy keeps
    // its destination but is never installed unless explicitly included.
    let phrases = ["if you need ", "if you want ", "if you'd like", "if needed",
        "if you are having this problem", "if you have this problem", "if you are experiencing"];
    let conditional = has_install_verb(lower) && phrases.iter().any(|phrase| lower.contains(phrase));
    let conditional_source = conditional.then(|| infer_source_from_line(lower, inputs.source_candidates, &document_folder)).flatten();
    if has_optional_marker(lower)
    {
        let optional_source = infer_source_from_line(&evidence_context, inputs.source_candidates, &document_folder);
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Optional,
                source: optional_source,
                target: None,
                confidence: ConfidenceScore {
                    value: WRAP_HINT_CONFIDENCE,
                    reasons: vec!["optional/bonus wording".to_string()],
                },
            },
        ));
    }
    let requirement = has_requirement(lower) && !has_negated_requirement(lower) && conditional_source.is_none() && !crate::planning::readme_prose::is_requirement_advice(lower) && !crate::planning::readme_prose::is_provenance_credit_line(lower);
    if requirement
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: requirement_target_from_line(&evidence_context, trimmed),
                confidence: ConfidenceScore {
                    value: GTA3_IMG_CONFIDENCE,
                    reasons: vec!["requirement wording".to_string()],
                },
            },
        ));
    }
    let install_verb = has_install_verb(lower);
    let install_section = context
        .section
        .as_deref()
        .map(is_install_section_heading)
        .unwrap_or(false);
    if !install_verb || crate::planning::readme_prose::is_requirement_advice(lower)
    {
        return None;
    }
    // A sentence naming several asset folders ("models,anim,data folders") is
    // expanded by `readme_multi_folder_instructions` before this function is
    // called. If that expansion could not resolve every named folder, keep the
    // line for review with no source or target rather than guessing one.
    let listed_folders = asset_folders_named_in_line(lower);
    if listed_folders.len() >= MATCH_MIN_FOLDERS
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Copy,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: crate::settings::readme_review_confidence(),
                    reasons: vec![format!(
                        "the sentence names {} asset folders; map each folder explicitly",
                        listed_folders.len()
                    )],
                },
            },
        ));
    }
    // A readme that names a quoted folder ("the 'GTA San Andreas' folder")
    // describes a layout this package must contain. A superseded readme can
    // name a folder from an older version; borrowing an unrelated folder for
    // it would install the wrong tree, so such a sentence stays for review.
    let quoted_sources = quoted_folder_names_in_text(trimmed);
    let mut resolved_quotes = Vec::new();
    for name in &quoted_sources
    {
        let words = name_words(&name.to_ascii_lowercase());
        let Some(source) =
            listed_folder_source(&words, inputs.source_candidates, &document_folder)
        else
        {
            return Some(review_only_instruction(
                &instruction_context,
                format!("the readme names the folder `{name}`, which this package does not contain"),
            ));
        };
        resolved_quotes.push(source);
    }
    if resolved_quotes.len() > 1
    {
        return Some(review_only_instruction(
            &instruction_context,
            "the sentence quotes several folders; map each explicitly".to_string(),
        ));
    }
    let quoted_source = resolved_quotes.into_iter().next();
    let mut source = match quoted_source
    {
        Some(source) => Some(source),
        None => infer_source_from_line(&evidence_context, inputs.source_candidates, &document_folder),
    };
    let absolute_target = inputs.adapter
        .and_then(|adapter| adapter.readme_path_target(&report.game_root, &target_context))
        .and_then(|path| relative_game_target(&report.game_root, &path));
    // A quoted file name is the source of the copy when the folder the parser
    // matched is really a destination segment: "Drag and drop \"handling.dat\"
    // to GTA IV \ TBoGT \ common \ data" must copy the file, not the TBoGT
    // folder into its own subtree.
    if let Some(file) = quoted_file_source(report, trimmed, absolute_target.as_deref())
    {
        let folder_is_destination = source.as_deref().is_some_and(|folder| {
            absolute_target
                .as_deref()
                .is_some_and(|target| target_names_folder(target, folder))
        });
        if folder_is_destination
        {
            source = Some(file);
        }
    }
    source = conditional_source.clone().or(source);
    let source_named_on_line = source.is_some();
    if !source_named_on_line
        && let Some(url) = crate::planning::readme_prose::external_download_url(
            trimmed,
            context.continuation.as_deref(),
        )
    {
        // The line says to install something the package does not ship and
        // points at a download: a requirement, not a copy of package content.
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: Some(url),
                confidence: ConfidenceScore {
                    value: GTA3_IMG_CONFIDENCE,
                    reasons: vec!["external download link".to_string()],
                },
            },
        ));
    }
    if let Some(archive) = absolute_target.as_deref().and_then(archive_target_path)
    {
        // A destination inside a container archive (`pc/anim/anim.img`) is an
        // archive insertion, not a folder to copy loose files into. The files
        // become OpenIV manual payloads with this line as their evidence.
        return Some(review_only_instruction(
            &instruction_context,
            format!(
                "the readme places this content inside the archive `{archive}`; apply it with the game's archive tool, not as loose files"
            ),
        ));
    }
    if let Some(archive) = &context.step_archive
        && lower.contains("archive")
    {
        return Some(review_only_instruction(&instruction_context, format!("the readme places this content inside the archive `{archive}`; apply it with the game's archive tool, not as loose files")));
    }
    let target = absolute_target
        .map(|target| crate::planning::readme_prose::target_with_named_folder(trimmed, source.as_deref(), target))
        .or_else(|| {
            infer_target_from_line(
                &evidence_context,
                source.as_deref(),
                inputs.game_root_aliases,
                inputs.adapter,
            )
            .map(|target| {
                let keep_name = target == "."
                    && !crate::planning::readme_prose::is_game_root_folder_name(
                        source.as_deref(),
                        inputs.game_root_aliases,
                    );
                if keep_name
                {
                    crate::planning::readme_prose::target_with_named_folder(trimmed, source.as_deref(), target)
                }
                else
                {
                    target
                }
            })
        })
        .or_else(|| step_folder_target(trimmed, context.step_folder.as_deref()));
    if source.is_none()
    {
        // A line that quotes a specific file ("move \"d3d9.dll\" …") must only
        // map to a package folder that actually contains that file; otherwise
        // the instruction refers to a download and must stay source-less
        // rather than borrowing an unrelated folder that happens to exist.
        let named_files = quoted_file_names_in_text(trimmed);
        source = if named_files.is_empty()
        {
            infer_source_from_target_and_contents(target.as_deref(), report)
        }
        else
        {
            source_containing_named_file(report, &named_files)
        };
    }
    // A readme inside one option variant describes that variant. A source
    // inferred into a sibling choice folder belongs to the other variant, so
    // the instruction must not claim it.
    if source.as_deref().is_some_and(|source| {
        source_belongs_to_another_option(source, &document.path, &report.option_groups)
    })
    {
        source = None;
    }
    let mut confidence = copy_instruction_score(CopyInstructionScoreInput {
        source: &source,
        target: &target,
        line: &evidence_context,
        install_verb,
        install_section,
    });
    // Deletion guidance is not a copy destination; keep it out of auto.
    if ["delete", "remove", "apagar", "borrar", "eliminar"].iter().any(|word| lower.contains(word))
    {
        confidence.value = confidence.value.min(crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP);
        confidence.reasons.push("deletion guidance".to_string());
    }
    let action = if conditional_source.is_some()
    {
        // Offered, not applied: the condition is the author's, and only the
        // profile can decide whether it holds.
        confidence.value = confidence
            .value
            .min(crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP);
        confidence
            .reasons
            .push("conditional install: include the source explicitly".to_string());
        ReadmeAction::ConditionalCopy
    }
    else
    {
        ReadmeAction::Copy
    };
    return Some(readme_instruction(
        &instruction_context,
        ReadmeInstructionDraft {
            action,
            source,
            target,
            confidence,
        },
    ));
}

/// Whether a readme under one install option inferred a source inside a
/// different option of the same package: the readme describes its own variant,
/// so the sibling's files are not its payload.
fn source_belongs_to_another_option(
    source: &str,
    document_path: &str,
    option_groups: &[String],
) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let document = normalize_path(document_path).to_ascii_lowercase();
    let options: Vec<String> = option_groups
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    let Some(owner) = options
        .iter()
        .find(|option| path_is_under_folder(&document, option))
    else
    {
        return false;
    };
    if path_is_under_folder(&source, owner)
    {
        return false;
    }
    return options
        .iter()
        .any(|option| option != owner && path_is_under_folder(&source, option));
}

struct ReadmeContextParts<'a>
{
    line: &'a str,
    paragraph: &'a str,
    section: &'a Option<String>,
}

/// A normalized paragraph longer than this is a notes document, not one
/// installation thought; its distant paths must not become this line's source
/// or destination.
const MAX_INSTRUCTION_PARAGRAPH_CHARS: usize = 400;

/// The instruction line plus a wrapped following line (when the line trails
/// off with a connector), normalized for matching.
fn readme_local_context(context: &ReadmeLineContext, line: &str) -> String
{
    return match &context.continuation
    {
        Some(continuation) => format!("{line} {}", normalize_readme_line(continuation)),
        None => line.to_string(),
    };
}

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

fn plugin_config_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    if !PLUGIN_CONFIG_EXTENSIONS.contains(&extension)
    {
        return None;
    }
    return Some(stem);
}

fn plugin_stem(name: &str) -> Option<&str>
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

fn is_quote_character(character: char) -> bool
{
    return matches!(
        character,
        '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'
    );
}

fn is_after_destination_preposition(before: &str) -> bool
{
    // "to \"modloader\"" and "to your \"modloader\"" both name a destination;
    // a possessive or article may sit between the preposition and the name.
    const DESTINATION: [&str; 6] = ["to", "into", "in", "at", "inside", "within"];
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

fn quoted_spans_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    return quoted_span_ranges(text)
        .into_iter()
        .map(|range| span_text(&characters, range))
        .filter(|name| !name.is_empty())
        .collect();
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
