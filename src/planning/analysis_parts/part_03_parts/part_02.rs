
fn infer_source_from_target_and_contents(
    target: Option<&str>,
    report: &PackageReport,
) -> Option<String>
{
    let target = target?.to_ascii_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if target == "cleo_plugins" || target == "cleo_plugin" || target.ends_with("/cleo_plugins")
    {
        return source_with_extensions(report, &["cleo"])
            .or_else(|| source_named_like(report, &["cleo_plugins", "cleo_plugin"]));
    }
    if target == "cleo_text" || target.ends_with("/cleo_text")
    {
        return source_with_extensions(report, &["fxt"])
            .or_else(|| source_named_like(report, &["cleo_text"]));
    }
    if target == "cleo_modules" || target.ends_with("/cleo_modules")
    {
        return source_named_like(report, &["cleo_modules"]);
    }
    if target == "cleo_saves" || target.ends_with("/cleo_saves")
    {
        return source_named_like(report, &["cleo_saves"]);
    }
    if target == "cleo"
    {
        return source_with_extensions(report, &["cs", "cs4", "cs3", "fxt"])
            .or_else(|| source_named_like(report, &["cleo"]));
    }
    if target == "modloader"
    {
        return source_with_game_mirror(report)
            .or_else(|| source_with_extensions(report, &["dff", "txd"]))
            .or_else(|| source_named_like(report, &["modloader"]));
    }
    if target.ends_with("/gta3.img")
    {
        return source_with_extensions(report, &["dff", "txd"])
            .or_else(|| source_named_like(report, &["gta3.img", "models"]));
    }
    if matches!(
        target.as_str(),
        "data" | "models" | "text" | "anim" | "audio"
    )
    {
        return source_named_like(report, &[&target]);
    }
    if target == "."
    {
        return source_with_extensions(report, &["asi", "dll", "ini"]);
    }
    return None
}

fn source_with_extensions(report: &PackageReport, extensions: &[&str]) -> Option<String>
{
    let mut common: Option<Vec<String>> = None;
    let mut tops: BTreeSet<String> = BTreeSet::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let matched = extensions.iter().any(|extension| path.to_ascii_lowercase().ends_with(&format!(".{extension}")));
        if !matched
        {
            continue;
        }
        let parts: Vec<String> = path.split('/').map(str::to_string).collect();
        tops.insert(if parts.len() > 1 { parts[0].clone() } else { ".".to_string() });
        let parents = &parts[..parts.len().saturating_sub(1)];
        common = Some(match common {
            None => parents.to_vec(),
            Some(current) => current.iter().zip(parents).take_while(|(left, right)| left == right).map(|(left, _)| left.clone()).collect(),
        });
    }
    let common = common?;
    if common.is_empty()
    {
        return shortest_source(tops);
    }
    return Some(common.join("/"));
}

fn source_named_like(report: &PackageReport, names: &[&str]) -> Option<String>
{
    return package_source_candidates(report)
        .into_iter()
        .find(|candidate| {
            let name = file_name(&candidate.to_ascii_lowercase()).to_string();
            names.iter().any(|expected| &name == expected)
        })
}

fn package_source_candidates(report: &PackageReport) -> Vec<String>
{
    let mut candidates = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        for depth in 1..=parts.len().min(MAX_TARGET_PATH_DEPTH)
        {
            candidates.insert(parts[..depth].join("/"));
        }
    }
    return candidates.into_iter().collect()
}

fn source_with_game_mirror(report: &PackageReport) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.iter().any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "data" | "models" | "text" | "anim" | "audio"
            )
        })
        {
            roots.insert(top_level_or_parent_source(&path));
        }
    }
    return shortest_source(roots)
}

/// Whether the target path begins with the folder's name, so the folder is a
/// destination segment rather than the source.
fn is_target_naming_folder(target: &str, folder: &str) -> bool
{
    let name = file_name(&normalize_path(folder).to_ascii_lowercase()).to_string();
    if name.is_empty()
    {
        return false;
    }
    let target = target.to_ascii_lowercase();
    return target == name || target.starts_with(&format!("{name}/"));
}

/// File names a raw readme line quotes (`move "d3d9.dll" …`). The normalized
/// line strips dots and quotes, so this must read the original text. Only
/// quoted names are used: an unquoted `gta_sa.exe` usually locates the game
/// folder rather than naming a file to copy.
pub(crate) fn quoted_file_names_in_text(text: &str) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    for (index, segment) in text
        .split(['"', '\u{201c}', '\u{201d}', '\''])
        .enumerate()
    {
        if index % MATCH_PAIR_INDEX == 0
        {
            continue;
        }
        let lower = segment.trim().to_ascii_lowercase();
        if lower.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((stem, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let plausible = stem.len() >= MATCH_MIN_STEM_CHARS
            && extension.len() >= MATCH_MIN_EXTENSION_CHARS
            && extension.len() <= MATCH_MAX_EXTENSION_CHARS
            && extension
                .chars()
                .all(|character| character.is_ascii_alphabetic());
        if plausible && !names.contains(&lower)
        {
            names.push(lower);
        }
    }
    return names;
}

/// The package source that actually contains one of the named files, so an
/// instruction about a downloaded file never borrows an unrelated folder.
fn source_containing_named_file(report: &PackageReport, names: &[String]) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        if entry.is_dir
        {
            continue;
        }
        let path = normalize_path(&entry.path);
        let name = file_name(&path).to_ascii_lowercase();
        if !names.contains(&name)
        {
            continue;
        }
        roots.insert(top_level_or_parent_source(&path));
    }
    return shortest_source(roots);
}

fn requirement_target_from_line(line: &str, raw: &str) -> Option<String>
{
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_modloader_mention(line)
    {
        return Some("Mod Loader".to_string());
    }
    if line.contains("asi loader") || line.contains("asiloader")
    {
        return Some("ASI Loader".to_string());
    }
    if line.contains("scripthook") || line.contains("script hook")
    {
        return Some("ScriptHook".to_string());
    }
    if line.contains("silentpatch") || line.contains("silent patch")
    {
        return Some("SilentPatch".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if line.contains("1 0 exe")
        || line.contains("original exe")
        || line.contains("hoodlum exe")
        || line.contains("us 1 0")
    {
        return Some("GTA SA 1.0 executable".to_string());
    }
    if let Some(target) = crate::planning::readme_prose::clean_game_requirement(line)
    {
        return Some(target);
    }
    return crate::planning::readme_prose::requirement_target_from_raw(raw);
}

const NEGATED_PHRASES: [&str; 15] = [
    "not needed",
    "no need",
    "don't need",
    "dont need",
    "do not need",
    "doesn't need",
    "does not need",
    "isn't needed",
    "is not needed",
    "aren't needed",
    "are not needed",
    "not required",
    "isn't required",
    "is not required",
    "without needing",
];
/// A requirement marker inside a negated clause ("no additional mod … is
/// needed") states the opposite: nothing has to be installed.
fn has_negated_requirement(line: &str) -> bool
{
    if NEGATED_PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let Some(needed_at) = line.find("needed") else {
        return false;
    };
    // The window is counted in bytes; it starts at the first whole character
    // inside it, or a character outside ASCII straddling its start would be
    // cut through (and reading the readme would panic).
    let mut window_start = needed_at.saturating_sub(MATCH_WINDOW_BEFORE_CHARS);
    while !line.is_char_boundary(window_start)
    {
        window_start += 1;
    }
    let window = &line[window_start..needed_at];
    let before_is_negated = window.contains(" no ")
        || window.ends_with("no ")
        || window.contains("without ");
    return before_is_negated || line.trim_start().starts_with("no ");
}

fn copy_instruction_score(input: CopyInstructionScoreInput<'_>) -> ConfidenceScore
{
    let mut confidence: f32 = COPY_SCORE_BASE;
    let mut reasons = Vec::new();
    if input.source.is_some()
    {
        confidence += COPY_SCORE_VERB_BONUS;
        reasons.push("source matched readme/package contents".to_string());
    }
    if input.target.is_some()
    {
        confidence += COPY_SCORE_TARGET_BONUS;
        reasons.push("target resolved to a game folder".to_string());
    }
    if input.install_verb
    {
        confidence += COPY_SCORE_SOURCE_BONUS;
        reasons.push("install/copy verb present".to_string());
    }
    if input.install_section
    {
        confidence += COPY_SCORE_CONTENT_BONUS;
        reasons.push("inside install/manual section".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has_game_root_mention(input.line) || has_cleo_mention(input.line) || has_modloader_mention(input.line)
    {
        confidence += COPY_SCORE_CONTEXT_BONUS;
        reasons.push("target wording is explicit".to_string());
    }
    if input.line.contains("contents")
    {
        confidence -= COPY_SCORE_AMBIGUITY_PENALTY;
        reasons.push("source wording says contents; review destination shape".to_string());
    }
    if input.source.is_none()
    {
        reasons.push("source not found".to_string());
    }
    if input.target.is_none()
    {
        reasons.push("target not found".to_string());
    }
    return ConfidenceScore {
        value: confidence.clamp(0.0, COPY_SCORE_MAX),
        reasons,
    }
}

fn add_readme_instruction_hint(instruction: &ReadmeInstruction, hints: &mut BTreeSet<String>)
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    hints.insert(format!(
        "readme instruction {} {} -> {} confidence {:.0}% ({}, line {}){}",
        instruction.action,
        source,
        target,
        instruction.confidence * CONFIDENCE_PERCENT_SCALE,
        instruction.source_readme,
        instruction.line_number,
        crate::planning::readme_prose::review_reason_note(
            &instruction.confidence_reasons,
            if instruction.confidence >= crate::settings::readme_auto_confidence()
            {
                crate::planning::readme_prose::ReviewNote::AutoProposed
            }
            else
            {
                crate::planning::readme_prose::ReviewNote::NeedsReview
            },
        )
    ));
}

fn is_readme_section_heading(line: &str) -> bool
{
    // "Optional files:" heads a section; "2. (Optional) Copy the HD folder"
    // is a step, and a heading is never read as one.
    let optional_heading = has_line_token(LineNeedle { line, needle: "optional" }) && !has_install_verb(line);
    return is_install_section_heading(line)
        || optional_heading
        || has_line_token(LineNeedle { line, needle: "requirements" })
        || has_line_token(LineNeedle { line, needle: "requirement" })
        || has_line_token(LineNeedle { line, needle: "compatibility" })
}

fn has_install_verb(line: &str) -> bool
{
    return [
        "copy",
        "copied",
        "copying",
        "put",
        "paste",
        "place",
        "placed",
        "move",
        "moved",
        "extract",
        "extracted",
        "unpack",
        "unpacked",
        "unzip",
        "unzipped",
        "drag",
        "drop",
        "transfer",
        "install",
        // "Replace handling.dat in your common/data folder": a readme that
        // overwrites a game file says where the copy goes, as "copy" does.
        "replace",
        "overwrite",
        "copiar",
        "copie",
        // Portuguese and Spanish readmes (two of the language packs) say
        // "coloque/jogue a pasta na pasta modloader" and "pega/pon la carpeta
        // en modloader" far more often than "copie".
        "copia",
        "coloque",
        "coloca",
        "jogue",
        "cole",
        "mova",
        "extraia",
        "substitua",
        "pega",
        "pegue",
        "pon",
        "ponga",
        "mueve",
        "mueva",
        "extrae",
        "reemplaza",
        "reemplace",
        "skopiuj",
        "skopiruyte",
        "instalar",
        "instalacja",
        "ustanovka",
    ]
    .iter()
    .any(|word| has_line_token(LineNeedle { line, needle: word }))
        || has_cyrillic_install_verb(line)
}

fn is_install_section_heading(line: &str) -> bool
{
    let words = line.split_whitespace().count();
    return words <= SHORT_LINE_WORD_LIMIT
        && (has_line_token(LineNeedle { line, needle: "install" })
            || has_line_token(LineNeedle { line, needle: "installation" })
            || has_line_token(LineNeedle { line, needle: "manual" }))
}

fn has_requirement(line: &str) -> bool
{
    return line.contains("requires")
        || line.contains("require ")
        || line.contains("requirement")
        || line.contains("dependencies")
        || line.contains("dependency")
        || line.contains("needed")
        || line.contains("need ")
        || line.contains("must have")
        || line.contains("you need")
}

fn has_optional_marker(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "optional" })
        || has_line_token(LineNeedle { line, needle: "bonus" })
        || line.contains("for rosa")
        || line.contains("compatibility patch")
        || line.contains("if you want")
        || has_localized_conditional_offer(line)
        || localized_optional_start(line).is_some()
}

/// Whether a compatibility paragraph declares named incompatibilities, so its
/// list items inherit the meaning ("These mods are NOT compatible with X:").
pub(crate) fn has_incompatibility_declaration(paragraph: &str) -> bool
{
    return paragraph.contains("not compatible") || paragraph.contains("incompatible");
}

/// The line of a compatibility paragraph that actually declares the
/// incompatibility. A list item inheriting that meaning must quote the author's
/// warning (`WARNING Incompatible with German version!`), not only its own label
/// (`* Nude Mod`), or the conflict reads as if the label were the accusation.
pub(crate) fn paragraph_incompatibility_clause(paragraph: &str) -> Option<String>
{
    for line in paragraph.lines()
    {
        let lower = line.to_ascii_lowercase();
        if lower.contains("not compatible") || lower.contains("incompatible")
        {
            return Some(line.trim().to_string());
        }
    }
    return None;
}

fn has_load_after_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority after", "load after", "loads after"]).is_some();
}

fn has_load_before_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority before", "load before", "loads before"]).is_some();
}
