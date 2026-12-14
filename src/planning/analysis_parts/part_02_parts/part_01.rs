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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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

/// The next non-empty line when this line ends in a connector, so a readme that
/// wraps a path onto the following line ("copy the miura folder to" /
/// "x:\Grand Theft Auto V\update\x64\dlcpacks") still yields one instruction.
/// An unfinished sentence wrapped just before its destination ("Copy the files
/// from the data folder" / "to your modloader folder.") continues the same
/// way; a finished one followed by "To uninstall, …" does not.
fn readme_line_continuation(lines: &[&str], index: usize) -> Option<String>
{
    let original = lines.get(index)?.trim();
    let current = normalize_readme_line(original);
    let connector = current.ends_with(" to")
        || current.ends_with(" into")
        || current.ends_with(" in")
        || current.ends_with(" at")
        || current.ends_with(':');
    let unfinished = !original.ends_with(['.', '!', '?', ';', ')']);
    for line in lines.iter().skip(index + 1)
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            return None;
        }
        let leads_with_destination = normalized
            .split_whitespace()
            .next()
            .is_some_and(|word| DESTINATION_MARKERS.contains(&word));
        let wrapped_destination = unfinished && leads_with_destination;
        // A bare download link on the next line belongs to this instruction
        // ("FIRST, use this mod and install it." / "https://…").
        let download_link = crate::planning::readme_prose::is_download_link_line(trimmed);
        let continues_instruction = connector || wrapped_destination || download_link;
        if continues_instruction
        {
            return Some(trimmed.to_string());
        }
        return None;
    }
    return None;
}

/// "Put bmyst.dff and bmyst.txd in gta3.img" names two package files, but a
/// step whose target the list reader cannot place falls back to one
/// instruction for its first file, and the plan narrowed the install to that
/// file: the model went in without its texture. Every other file the line
/// names gets the same placement.
fn with_other_named_files(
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

fn has_readme_line_paragraph_text(line: &str) -> bool
{
    return !line.trim().is_empty();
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
