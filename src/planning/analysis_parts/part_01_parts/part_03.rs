
/// Sibling installer payloads that are alternatives — one `.oiv` per version
/// (`Realism Version` / `Variety Version`), `StandardFull` / `Only Sound` —
/// share a choice group, so the step list shows one decision instead of two
/// files that look jointly required. Sequential installers (`PART ONE` /
/// `PART TWO`) are cumulative and never grouped.
fn mark_manual_payload_choice_groups(report: &mut PackageReport)
{
    let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for (index, payload) in report.manual_payloads.iter().enumerate()
    {
        let lower = payload.path.to_ascii_lowercase();
        let Some((_, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        if is_sequential_installer_name(name)
        {
            continue;
        }
        if !has_choice_marker_mention(name, "")
        {
            continue;
        }
        let parent = lower
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        groups
            .entry((parent.to_string(), extension.to_string(), payload.tool.clone()))
            .or_default()
            .push(index);
    }
    for ((parent, extension, _), members) in groups
    {
        if members.len() < MATCH_MIN_MEMBERS
        {
            continue;
        }
        let count = members.len();
        let label = if parent.is_empty()
        {
            "installer choice".to_string()
        }
        else
        {
            parent.clone()
        };
        for index in members
        {
            report.manual_payloads[index].choice_group = Some(label.clone());
        }
        let location = if parent.is_empty() {
            "at the package root".to_string()
        } else {
            format!("under `{parent}`")
        };
        report.context_hints.insert(format!(
            "{count} alternative `.{extension}` packages {location} — apply one"
        ));
    }
}

/// Installer parts that belong together: `PART ONE`/`PART TWO`, disks and
/// volumes are cumulative, not alternatives.
fn is_sequential_installer_name(name: &str) -> bool
{
    return name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| matches!(token, "part" | "disk" | "disc" | "volume"));
}

fn payload_evidence_keys(path: &str) -> Vec<String>
{
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let mut keys = Vec::new();
    let Some(name) = parts.last() else {
        return keys;
    };
    // An extensionless name (`WEAPONS`, `EXPLOSIONS`) is an ordinary word and
    // matches prose; only names with an extension are strong evidence keys.
    if name.contains('.')
    {
        keys.push((*name).to_string());
    }
    if parts.len() >= MATCH_MIN_PATH_PARTS
    {
        let parent = parts[parts.len() - MATCH_MIN_PATH_PARTS];
        // Generic folder names would match almost any readme sentence. Only a
        // distinctive (multi-word or separated) parent is evidence: `textures`
        // appears in ordinary prose ("HD blood textures"), `Fivem Files` does
        // not.
        let generic = [
            "files", "file", "data", "folder", "mods", "add-on", "addon", "replace",
        ];
        let is_distinctive = parent.contains(' ') || parent.contains('-') || parent.contains('_');
        let is_evidence_folder = parent.len() >= MATCH_MIN_EVIDENCE_CHARS && is_distinctive && !generic.contains(&parent);
        if is_evidence_folder
        {
            keys.push(parent.to_string());
        }
    }
    return keys;
}

fn find_readme_line(documents: &[ReadmeDocument], keys: &[String]) -> Option<String>
{
    for document in documents
    {
        let found = document.text.lines().enumerate().find_map(|(index, raw)| {
            let line = raw.trim();
            if line.is_empty()
            {
                return None;
            }
            let lower = line.to_ascii_lowercase();
            if !keys.iter().any(|key| lower.contains(key))
            {
                return None;
            }
            return Some(format!("{} line {}: {line}", document.path, index + 1));
        });
        if found.is_some()
        {
            return found;
        }
    }
    return None;
}

/// A package whose readme rules out the adapter's loader layout must not get a
/// loader root from the mirror heuristic. GTA SA readmes say "not compatible
/// with ModLoader installation" for packages meant to sit directly in the game
/// tree; without this the detector still routes `data/`/`models/` into
/// `modloader/<mod>` and delivers any root-level ASI a second time.
fn apply_readme_placement_vetoes(report: &mut PackageReport)
{
    let Some(adapter) = discover_install_at(&report.game_root).map(|install| install.adapter)
    else
    {
        return;
    };
    let vetoed = report
        .readme_documents
        .iter()
        .any(|document| is_loader_ruled_out(&document.text.to_lowercase(), adapter));
    if !vetoed
    {
        return;
    }
    let mut kept = Vec::with_capacity(report.install_candidates.len());
    let mut absorbed_components = BTreeSet::new();
    let mut absorbed_notes = BTreeSet::new();
    let candidates = std::mem::take(&mut report.install_candidates);
    let has_whole_package_root = candidates
        .iter()
        .any(|candidate| candidate.source_root == ".");
    for mut candidate in candidates
    {
        if !candidate.target_strategy.contains("modloader")
        {
            kept.push(candidate);
            continue;
        }
        candidate.target_strategy = README_VETO_TARGET_STRATEGY.to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        if has_whole_package_root && candidate.source_root != "."
        {
            // The whole-package root mirrored into the game tree already
            // delivers this candidate's files; merge its evidence instead of
            // planning the same destination twice.
            absorbed_components.extend(candidate.component_paths);
            absorbed_notes.extend(candidate.notes);
            continue;
        }
        kept.push(candidate);
    }
    if let Some(root) = kept.iter_mut().find(|candidate| candidate.source_root == ".")
    {
        root.component_paths.extend(absorbed_components);
        root.notes.extend(absorbed_notes);
    }
    report.install_candidates = kept;
    report.context_hints.insert(
        "readme rules out the loader layout; the payload is planned directly in the game tree"
            .to_string(),
    );
}

/// Target strategy for a package whose readme vetoes the loader: not
/// `game root`, which maps to the bootstrap kind and never runs.
const README_VETO_TARGET_STRATEGY: &str = "game directory (loader layout vetoed)";

const MAX_README_BYTES: usize = 16 * 1024;
fn collect_readme_documents(report: &mut PackageReport) -> Result<(), AppError>
{
    let mut documents = Vec::new();
    let mut injectable = Vec::new();
    for readme in report.readmes.iter().take(README_SAMPLE_LIMIT).filter(|readme| !is_change_log_name(readme))
    {
        if let Some(raw) = read_package_text_file(&report.package, readme, MAX_README_BYTES)?
        {
            // Word/HTML install notes carry the same instructions as .txt; strip
            // the markup before any readme analysis sees them.
            let text = document_text(readme, &raw);
            add_readme_context_hints(&text, &mut report.context_hints);
            // ModLoader's std.data claims `.txt` and scans readmes for pasteable
            // data lines (handling/weapon/carcols/…), so a readme full of data can
            // silently inject it once the mod is under `modloader/`. Flag it.
            if has_readme_injectable_table(&text)
            {
                injectable.push(readme.clone());
            }
            documents.push(ReadmeDocument {
                path: readme.clone(),
                text,
            });
        }
    }
    for readme in injectable
    {
        report.risks.insert(format!(
            "readme `{readme}` contains data-table lines; ModLoader's std.data scans .txt files \
             and may inject them as game data — review before installing as ModLoader content"
        ));
    }
    report.readme_documents = documents;
    return Ok(());
}

/// Whether a readme's text carries lines that look like GTA data-table rows (the
/// kind ModLoader's std.data pastes from `.txt`). Conservative: a non-comment line
/// with many numeric fields is the signature of handling.cfg / weapon.dat rows and
/// almost never appears in prose, keeping false positives low.
fn has_readme_injectable_table(text: &str) -> bool
{
    return text.lines().any(|raw| {
        let line = raw.trim();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with("//")
        {
            return false;
        }
        let numeric = line
            .split(|character: char| character.is_whitespace() || character == ',')
            .filter(|token| {
                let t = token.trim();
                !t.is_empty() && t.parse::<f64>().is_ok()
            })
            .count();
        numeric >= INJECTABLE_TABLE_MIN_NUMBERS
    });
}

fn collect_readme_instructions(report: &mut PackageReport)
{
    let source_candidates = package_source_candidates(report);
    let install = discover_install_at(&report.game_root);
    let adapter = install.as_ref().map(|install| install.adapter);
    let game_root_aliases = install_root_aliases(install.as_ref());
    let line_inputs = ReadmeLineInputs {
        source_candidates: &source_candidates,
        adapter,
        game_root_aliases: &game_root_aliases,
    };
    let mut instructions = Vec::new();
    for document in &report.readme_documents
    {
        // A changelog describes what once changed, not how to install this
        // package: its "fixed the CLEO copy" lines are not instructions.
        if is_change_log_document(&document.path)
        {
            continue;
        }
        for instruction in readme_document_instructions(document, &line_inputs, report)
        {
            add_readme_instruction_hint(&instruction, &mut report.context_hints);
            instructions.push(instruction);
        }
    }
    report.readme_instructions = instructions;
    report.conditional_sources = report.readme_instructions.iter()
        .filter(|instruction| instruction.action == ReadmeAction::ConditionalCopy)
        .filter_map(|instruction| instruction.source.clone()).collect::<BTreeSet<_>>()
        .into_iter().collect();
    crate::planning::conditional_options::register_conditional_options(report);
}

/// A changelog or release-notes document: history prose, never install steps.
fn is_change_log_document(path: &str) -> bool
{
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = match name.rsplit_once('.')
    {
        Some((stem, _)) => stem,
        None => name,
    };
    let words = stem
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    return matches!(
        words.as_str(),
        "changelog"
            | "change log"
            | "changes"
            | "history"
            | "news"
            | "release notes"
            | "releasenotes"
            | "whats new"
            | "what s new"
    );
}

/// Every instruction one readme document contributes. A line naming several
/// asset folders expands into one instruction per folder; otherwise the line
/// yields at most one.
fn readme_document_instructions(
    document: &ReadmeDocument,
    inputs: &ReadmeLineInputs<'_>,
    report: &PackageReport,
) -> Vec<ReadmeInstruction>
{
    let mut instructions = Vec::new();
    // Lowercased in full: a Cyrillic heading ("Без ModLoader") keeps its
    // capital through ASCII-only lowercasing and misses its phrase.
    let document_lower = document.text.to_lowercase();
    for context in readme_line_contexts(&document.text)
    {
        let multi =
            readme_multi_folder_instructions(document, &context, inputs, &report.entries);
        let mut found: Vec<ReadmeInstruction> = if multi.is_empty()
        {
            readme_instruction_from_line(document, &context, inputs, report)
                .map_or_else(Vec::new, |instruction| with_other_named_files(instruction, &context, &report.entries))
        }
        else
        {
            multi
        };
        if is_loader_free_alternative(&context, &document_lower, inputs.adapter)
        {
            found.iter_mut().for_each(offer_without_applying);
        }
        instructions.extend(found);
    }
    return instructions;
}

/// Whether a line belongs to the method for players without the loader (its
/// heading or paragraph says "without Mod Loader") in a readme that also
/// installs through it: the manager installs through the loader, so that
/// method is the other one, not this install's.
fn is_loader_free_alternative(context: &ReadmeLineContext, document_lower: &str, adapter: Option<GameAdapterId>) -> bool
{
    let Some(adapter) = adapter else {
        return false;
    };
    let scope = format!("{} {}", context.section.as_deref().unwrap_or_default(), context.paragraph).to_lowercase();
    let names_loader_free = adapter.loader_free_phrases().iter().any(|phrase| scope.contains(phrase));
    return names_loader_free && !is_loader_ruled_out(document_lower, adapter);
}

/// Keep a copy step as an offer below the automatic threshold, with the
/// reason it is not applied.
fn offer_without_applying(instruction: &mut ReadmeInstruction)
{
    if !matches!(instruction.action, ReadmeAction::Copy)
    {
        return;
    }
    let below_auto = crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP;
    instruction.confidence = instruction.confidence.min(below_auto);
    instruction
        .confidence_reasons
        .push("the readme's method for players without the loader; the loader's method installs".to_string());
}

fn collect_readme_insights(report: &mut PackageReport)
{
    let mut insights = Vec::new();
    add_instruction_insights(report, &mut insights);
    add_option_set_insights(report, &mut insights);
    add_readme_choice_insights(report, &mut insights);
    add_layout_insights(report, &mut insights);
    add_rule_pack_insights(report, &mut insights);
    add_dry_run_insights(report, &mut insights);
    add_override_insights(report, &mut insights);
    add_language_insights(report, &mut insights);
    report.readme_insights = insights;
}

fn add_instruction_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for instruction in &report.readme_instructions
    {
        let kind = match instruction.action {
            ReadmeAction::Copy => ReadmeInsightKind::Recipe,
            ReadmeAction::Requires => ReadmeInsightKind::Dependency,
            ReadmeAction::Conflict | ReadmeAction::DoNotInstall => ReadmeInsightKind::Conflict,
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => ReadmeInsightKind::OptionSet,
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => ReadmeInsightKind::Conflict,
        };
        let source = instruction.source.as_deref().unwrap_or("unknown source");
        let target = instruction.target.as_deref().unwrap_or("unknown target");
        let detail = match instruction.action {
            ReadmeAction::Copy => format!("recipe step: copy {source} to {target}"),
            ReadmeAction::Requires => format!("dependency requirement: {target}"),
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => format!("optional or conditional source: {source} -> {target}"),
            ReadmeAction::Conflict => "compatibility warning from readme".to_string(),
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => {
                "load-order or priority warning from readme".to_string()
            }
            ReadmeAction::DoNotInstall => "explicit do-not-install warning".to_string(),
        };
        let insight = readme_insight!(
            kind,
            instruction.action.to_string(),
            detail,
            ReadmeInsightMeta {
                source_readme: &instruction.source_readme,
                line_number: instruction.line_number,
                evidence: &instruction.text,
                confidence: instruction.confidence,
                rule_id: &format!("readme.{}", instruction.action),
            },
        );
        insights.push(insight);
    }
}

fn add_option_set_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for option in &report.option_groups
    {
        let insight = readme_insight!(
            ReadmeInsightKind::OptionSet,
            "package option".to_string(),
            format!("detected optional or mutually exclusive package folder: {option}"),
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: option,
                confidence: BASIC_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "layout.option-folder",
            },
        );
        insights.push(insight);
    }
}

/// Whether a lowercased readme rules out the adapter's loader layout: it says
/// so outright, or names an install without the loader and the loader nowhere
/// else. Beside another mention of the loader, "without `ModLoader`" names the
/// second of two methods the readme offers.
fn is_loader_ruled_out(lower: &str, adapter: GameAdapterId) -> bool
{
    if adapter.placement_veto_phrases().iter().any(|phrase| lower.contains(phrase))
    {
        return true;
    }
    let loader_free = adapter.loader_free_phrases();
    if !loader_free.iter().any(|phrase| lower.contains(phrase))
    {
        return false;
    }
    let mut rest = lower.to_string();
    for phrase in loader_free
    {
        rest = rest.replace(phrase, " ");
    }
    return !adapter.loader_readme_names().iter().any(|name| rest.contains(name));
}
