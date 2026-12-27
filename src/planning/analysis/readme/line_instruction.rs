//! Reads one readme line into an install instruction: its action, source, target and confidence.

use super::{ReadmeDocument, ReadmeLineContext, ReadmeLineInputs, PackageReport, ReadmeInstruction, combined_readme_context, ReadmeContextParts, readme_local_context, strip_url_words, ReadmeInstructionContext, readme_folder, has_generic_install_guidance, has_runnable_installer_name, installer_package_named_in_text, review_only_instruction, has_skip_install_marker, readme_instruction, ReadmeInstructionDraft, ReadmeAction, ConfidenceScore, has_incompatibility_declaration, has_conflict_marker, paragraph_incompatibility_clause, inherited_conflict_instruction, has_load_after_marker, load_after_target_from_contexts, has_load_before_marker, load_before_target_from_contexts, has_install_verb, has_localized_conditional_offer, localized_optional_start, infer_source_from_line, line_named_source, has_optional_marker, has_requirement, has_negated_requirement, requirement_target_from_line, is_install_section_heading, asset_folders_named_in_line, quoted_folder_names_in_text, quoted_folder_source, relative_game_target, quoted_file_source, is_target_naming_folder, archive_target_path, line_stated_target, infer_target_from_line, step_folder_target, mirrored_destination_source, runtime_step_requirement, quoted_file_names_in_text, infer_source_from_target_and_contents, source_containing_named_file, is_source_of_another_option, copy_instruction_score, CopyInstructionScoreInput};

pub(in crate::planning::analysis) const EXPLICIT_SCRIPT_CONFIDENCE: f32 = 0.88;

pub(in crate::planning::analysis) const SCRIPT_TEXT_CONFIDENCE: f32 = 0.74;

pub(in crate::planning::analysis) const ROOT_HINT_CONFIDENCE: f32 = 0.66;

pub(in crate::planning::analysis) const WRAP_HINT_CONFIDENCE: f32 = 0.62;

pub(in crate::planning::analysis) const ARCHIVE_TARGET_CONFIDENCE: f32 = 0.82;

pub(in crate::planning::analysis) const MATCH_MIN_FOLDERS: usize = 2;

pub(in crate::planning::analysis) const MATCH_CONFIDENCE_STEP: f32 = 0.01;

pub(in crate::planning::analysis) fn readme_instruction_from_line(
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
        let local_context = readme_local_context(context, lower);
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
    if has_generic_install_guidance(lower, inputs.game_context.installer_package_extensions())
        || has_runnable_installer_name(trimmed, lower)
    {
        return None;
    }
    // A readme that names an installer package (`Tunnel Light Fix.oiv`) is
    // giving an OpenIV step. Copying the folder that holds the package would
    // install nothing the game reads and pollute the target.
    if let Some(package) = installer_package_named_in_text(
        trimmed,
        inputs.game_context,
    )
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
                    value: EXPLICIT_SCRIPT_CONFIDENCE,
                    reasons: vec!["explicit do-not-install wording".to_string()],
                },
            },
        ));
    }
    let list_item = trimmed.starts_with(['-', '*', '•', '–', '—']);
    let inherited_incompatibility =
        list_item && has_incompatibility_declaration(&context.paragraph);
    if has_conflict_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Conflict,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: SCRIPT_TEXT_CONFIDENCE,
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
    let conditional = has_install_verb(lower)
        && (phrases.iter().any(|phrase| lower.contains(phrase)) || has_localized_conditional_offer(lower));
    // "Optionally, copy the Night folder" and "(Optional) Copy the Night
    // folder" offer what follows the word; "copy the Main folder; optionally
    // edit the ini" still installs the Main folder.
    let optional_clause = ["optionally ", "optional "]
        .iter()
        .filter_map(|word| lower.find(word))
        .chain(localized_optional_start(lower))
        .min()
        .filter(|_| has_install_verb(lower))
        .map(|start| &lower[start..]);
    let conditional_source = conditional
        .then(|| infer_source_from_line(lower, inputs.source_candidates, &document_folder))
        .flatten()
        .or_else(|| optional_clause.and_then(|clause| line_named_source(clause, inputs.source_candidates, &document_folder)));
    // A choice the line offers is a conditional copy, not a note about
    // optional content: noted, it was neither installed nor offered.
    let optional_phrases = inputs
        .game_context
        .readme_spec()
        .map(|spec| return spec.optional_phrases.as_slice())
        .unwrap_or(&[]);
    if has_optional_marker(lower, optional_phrases) && conditional_source.is_none()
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
                target: requirement_target_from_line(&evidence_context, trimmed, inputs.game_context),
                confidence: ConfidenceScore {
                    value: ARCHIVE_TARGET_CONFIDENCE,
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
    let listed_folders = asset_folders_named_in_line(inputs.game_context, lower);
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
        let Some(source) = quoted_folder_source(name, inputs.source_candidates, &document_folder)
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
    // What the instruction's own line names outranks what another step of
    // the paragraph names: "2. Copy the modloader folder to your GTA SA
    // directory." copies the modloader folder, though "1. Copy the CLEO
    // folder …" names a folder earlier in the paragraph.
    let line_context = readme_local_context(context, lower);
    let candidates = inputs.source_candidates;
    let named_source = quoted_source.or_else(|| line_named_source(&line_context, candidates, &document_folder));
    // A source read from the rest of the paragraph is another step's object,
    // not this line's.
    let names_own_source = named_source.is_some();
    let mut source = named_source.or_else(|| infer_source_from_line(&evidence_context, candidates, &document_folder));
    let absolute_target = inputs
        .game_context
        .readme_path_target(&target_context)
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
                .is_some_and(|target| is_target_naming_folder(target, folder))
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
                    value: ARCHIVE_TARGET_CONFIDENCE,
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
            // Likewise its destination: beside "Requires CLEO 4." or a "Copy
            // the CLEO folder" step, "Copy the data folder to your GTA SA
            // directory" still goes to the game folder.
            let root_words = inputs.root_words;
            line_stated_target(
                &line_context,
                source.as_deref(),
                root_words,
                inputs.game_context,
            )
            .or_else(|| {
                infer_target_from_line(
                    &evidence_context,
                    source.as_deref(),
                    root_words,
                    inputs.game_context,
                )
            })
                .map(|target| {
                    let keep_name = target == "."
                        && !crate::planning::readme_prose::is_game_root_folder_name(
                            source.as_deref(),
                            &root_words.aliases,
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
        .or_else(|| step_folder_target(trimmed, context.step_folder.as_deref()))
        .map(|target| crate::planning::readme_prose::target_with_created_folder(trimmed, target));
    // "Copy handling.dat to GTAIV/common/data": the file's words also spell
    // the package's wrapper (`Handling/`), whose own common/data mirrors the
    // destination. Copied whole, the wrapper nests common/data twice; the
    // payload is the mirrored folder that holds the named file.
    if let Some(mirrored) = mirrored_destination_source(&report.entries, lower, source.as_deref(), target.as_deref())
    {
        source = Some(mirrored);
    }
    // "Install Ultimate ASI Loader into your game folder" installs a runtime
    // the package does not ship. Taken for a copy (of the package, or of what
    // the next step names), it planned that content where the runtime goes
    // and outranked the step that places it.
    let names_no_payload = !names_own_source && conditional_source.is_none();
    let mut runtime = None;
    if names_no_payload
    {
        let runtime_steps = inputs
            .game_context
            .readme_spec()
            .map(|spec| spec.runtime_steps.as_slice())
            .unwrap_or(&[]);
        runtime = runtime_step_requirement(lower, target.as_deref(), &report.entries, runtime_steps);
    }
    if let Some(runtime) = runtime
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: Some(runtime),
                confidence: ConfidenceScore {
                    value: ARCHIVE_TARGET_CONFIDENCE,
                    reasons: vec!["installs a runtime the package does not ship".to_string()],
                },
            },
        ));
    }
    if source.is_none()
    {
        // A line that quotes a specific file ("move \"d3d9.dll\" …") must only
        // map to a package folder that actually contains that file; otherwise
        // the instruction refers to a download and must stay source-less
        // rather than borrowing an unrelated folder that happens to exist.
        let named_files = quoted_file_names_in_text(trimmed);
        source = if named_files.is_empty()
        {
            let source_hints = inputs.game_context.readme_source_hints();
            infer_source_from_target_and_contents(target.as_deref(), report, source_hints)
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
        is_source_of_another_option(source, &document.path, &report.option_groups)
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
        root_words: inputs.root_words,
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

/// A normalized paragraph longer than this is a notes document, not one
/// installation thought; its distant paths must not become this line's source
/// or destination.
pub(in crate::planning::analysis) const MAX_INSTRUCTION_PARAGRAPH_CHARS: usize = 400;
