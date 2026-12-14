
fn should_push_readme_operation(
    instruction: &ReadmeInstruction,
    context: &PlanReadmeContext<'_>,
    folder_roots: &[ReadmeFolderRoot],
    collections: &mut PlanBuildCollections,
) -> bool
{
    let conditional = instruction.action == ReadmeAction::ConditionalCopy;
    if !matches!(
        instruction.action,
        ReadmeAction::Copy | ReadmeAction::ConditionalCopy
    )
    {
        return false;
    }
    if !conditional && instruction.confidence < context.auto_confidence
    {
        return false;
    }
    let source = match &instruction.source {
        Some(value) => normalize_path(value),
        None => return false,
    };
    let source = collapse_modloader_source(context.report, &context.options.game_root, &source);
    // An excluded root is left out whichever operation names it; readme
    // operations never checked, so excluding their root installed it anyway.
    if is_excluded_path(&source, &context.options.excludes)
    {
        return false;
    }
    if conditional && !is_include_naming_source(&context.options.includes, &source)
    {
        collections.warnings.push(format!(
            "conditional source offered, not applied: {source} (include it explicitly): {}",
            instruction.text
        ));
        return false;
    }
    let target = match &instruction.target {
        Some(value) => normalize_path(value),
        None => return false,
    };
    // Readme prose can name an absolute path or escape the package. Never turn
    // that into an operation: the plan's source is joined under the package.
    if path_from_package_root(&source).is_err()
    {
        collections.warnings.push(format!(
            "readme instruction skipped: unsafe or absolute source `{source}`: {}",
            instruction.text
        ));
        return false;
    }
    // A readme sentence can name one variant ("use the 1080p folder"); that is
    // still a choice, not an instruction to install every alternative.
    if is_optional_source(&source, &context.report.option_groups)
        && !is_option_selected(&context.options.includes, &source, &context.report.option_groups)
    {
        collections.warnings.push(format!(
            "readme instruction skipped: {source} is an unselected variant/option: {}",
            instruction.text
        ));
        return false;
    }
    let target_kind = readme_target_kind(&target);
    // An author-named folder root outranks a note about one file inside it when
    // the note moves that file to a different kind of destination (usually the
    // game root); otherwise the note adds a side copy and stands.
    if let Some(folder) = folder_roots
        .iter()
        .find(|folder| is_strictly_contained_by_source(&folder.source, &source))
    {
        if folder.kind != target_kind
        {
            collections.warnings.push(format!(
                "readme instruction skipped: the readme names {} as one install root, and this sentence moves one file inside it to a different target: {}",
                folder.source, instruction.text
            ));
            return false;
        }
    }
    let readme_target = match resolve_readme_target(&context.options.game_root, context.package_id, &target)
    {
        Ok(readme_target) => readme_target,
        Err(err) => {
            collections
                .warnings
                .push(format!("readme target skipped for {source}: {err}"));
            return false;
        }
    };
    let target_kind = readme_target.kind;
    let target_root = readme_target.root;
    // A runtime distribution's tree lives at the loader's own root; the
    // author's "into modloader" names that layer, not a package sandbox, so
    // the sentence confirms the bootstrap root instead of re-homing it.
    let (target_kind, target_root) = match collections.operations.iter().find(|operation| {
        operation.target_kind == TargetKind::Bootstrap
            && is_same_source_root(&operation.source_root, &source)
    }) {
        Some(runtime) => (runtime.target_kind, runtime.target_root.clone()),
        None => (target_kind, target_root),
    };
    let stats = context.index.stats(&source);
    if stats.file_count == 0
    {
        // A sentence can name a folder the readme talks about without that
        // folder being part of this package; never plan a copy of nothing.
        collections.warnings.push(format!(
            "readme instruction skipped: no package files under {source}: {}",
            instruction.text
        ));
        return false;
    }
    let mut notes = vec![format!("readme evidence: {}", instruction.text)];
    notes.extend(
        instruction
            .confidence_reasons
            .iter()
            .map(|reason| format!("readme confidence: {reason}")),
    );
    // Reconcile the instruction with the package-derived operations. When the
    // readme confirms the same source/target the package layout already
    // implies, keep one operation and attach the readme as evidence. When it
    // disagrees, the package layout wins and the disagreement is reported:
    // prose like "CLEO mods can also go inside modloader" is generic guidance,
    // not a placement decision for this package.
    let overlapping: Vec<usize> = collections
        .operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| has_source_overlap(&operation.source_root, &source))
        .map(|(index, _)| index)
        .collect();
    // A whole-package sentence ("place both DLL files into the game folder")
    // is the least specific placement; it never replaces the roots the package
    // layout already resolved.
    if source == "." && !overlapping.is_empty()
    {
        collections.warnings.push(format!(
            "readme instruction skipped: specific package roots are more precise than the whole package: {}",
            instruction.text
        ));
        return false;
    }
    if !overlapping.is_empty()
    {
        // The readme confirms an existing root: keep one operation and attach
        // the prose as evidence. Naming a source as one destination also
        // resolves that source's other candidate placements — they are
        // alternatives, not additional copies.
        // The destination is what matters: two kinds can name the same root
        // (ASI and direct-managed both install at the game root), and then the
        // sentence confirms the plan rather than competing with it.
        let confirmed = collections.operations.iter().position(|operation| {
            is_same_source_root(&operation.source_root, &source)
                && is_same_target_root(&operation.target_root, &target_root)
        });
        if let Some(index) = confirmed
        {
            collections.operations[index].notes.extend(notes);
            // The confirmed operation now covers the whole folder, including
            // parts that were split out as separate candidates.
            collections.operations[index].file_count = stats.file_count;
            collections.operations[index].total_bytes = stats.total_bytes;
            drop_alternative_source_operations(
                collections.operations,
                collections.warnings,
                &source,
                &target_root,
            );
            // The author named the whole folder, so a finer split inside it
            // that sends part of the folder elsewhere is an alternative
            // placement too (a CLEO subfolder beside a ModLoader root).
            if !is_source_file(&source, &context.report.entries)
            {
                absorb_refined_operations(
                    collections.operations,
                    collections.warnings,
                    &source,
                    &target_root,
                );
            }
            collections.warnings.push(format!(
                "readme instruction confirms package layout: {}",
                instruction.text
            ));
            return true;
        }
        // Package detection is finer than the sentence ("copy modloader",
        // "extract everything"): the specific roots keep their destinations —
        // unless the sentence names a real folder and every finer root is one of
        // its files. Then the author has stated the folder's destination, and
        // any file candidate that would send part of it elsewhere is an
        // alternative placement, not an additional copy. When every candidate
        // already lands inside the named target (a script going to CLEO/, text to
        // CLEO/cleo_text/), the split is the more precise plan and stands.
        let contained: Vec<usize> = overlapping
            .iter()
            .copied()
            .filter(|index| {
                let operation_source = &collections.operations[*index].source_root;
                // The folder's own operation counts as part of the author's
                // folder root; otherwise an equal-source candidate makes the
                // overlap look mixed and the sentence is skipped as "less
                // specific" even though it names the whole folder.
                return is_same_source_root(&source, operation_source)
                    || is_strictly_contained_by_source(&source, operation_source);
            })
            .collect();
        // A split that routes part of the folder *deeper* than the named
        // target (a script into CLEO/cleo_text) is more precise and stands.
        // Splits that all land at the named target itself flatten the
        // folder's own structure, so the folder copy wins instead.
        let deeper_route = overlapping.iter().any(|index| {
            let operation_target = &collections.operations[*index].target_root;
            return operation_target.starts_with(&target_root)
                && !is_same_target_root(operation_target, &target_root);
        });
        // A coarse detector root (a language wrapper) may own only files that
        // actually sit inside the author's folder. Then the named folder
        // covers that operation's payload too, and it is not a competing root.
        let payload_covered = overlapping.iter().all(|index| {
            is_operation_payload_within_folder(
                &collections.operations[*index].source_root,
                &source,
                &context.report.install_candidates,
            )
        });
        let names_one_folder = !overlapping.is_empty()
            && !is_source_file(&source, &context.report.entries)
            && !deeper_route
            && (contained.len() == overlapping.len() || payload_covered);
        if names_one_folder
        {
            drop_refined_operations(
                collections.operations,
                collections.warnings,
                &overlapping,
                &format!("the author's folder root {source} -> {target}"),
            );
            collections.operations.push(InstallOperation {
                source_root: source,
                target_kind,
                target_root,
                file_count: stats.file_count,
                total_bytes: stats.total_bytes,
                notes,
                optional: conditional,
            });
            collections.warnings.push(format!(
                "readme instruction applied: {}",
                instruction.text
            ));
            return true;
        }
        if !contained.is_empty()
        {
            // The author's folder root still owns files no specific operation
            // covers (a loose config beside a loader subtree). Install those
            // instead of dropping the sentence and leaving them manual.
            let rescued = residual_readme_operations(
                context,
                collections.operations,
                ResidualReadmeRequest {
                    source: &source,
                    target_kind,
                    target_root: &target_root,
                    notes: &notes,
                    optional: conditional,
                },
            );
            if !rescued.is_empty()
            {
                let count = rescued.len();
                collections.operations.extend(rescued);
                collections.warnings.push(format!(
                    "readme instruction applies to {count} file(s) outside the specific roots: {}",
                    instruction.text
                ));
                return true;
            }
            collections.warnings.push(format!(
                "readme instruction skipped: package layout is more specific than {source}: {}",
                instruction.text
            ));
            return false;
        }
        // The readme is finer than the package's coarse guess ("copy the
        // models folder into gta3.img"): the sentence refines the plan, so the
        // coarse root it replaces is dropped rather than installed twice.
        let refined: Vec<usize> = overlapping
            .iter()
            .copied()
            .filter(|index| {
                is_strictly_contained_by_source(&collections.operations[*index].source_root, &source)
            })
            .collect();
        let restated = RefinedSandboxCheck {
            refined: &refined,
            source: &source,
            target_root: &target_root,
        };
        if !refined.is_empty() && is_loaded_by_name_where_it_lies(context, collections.operations, &restated)
        {
            let confirmed = collections
                .operations
                .iter_mut()
                .enumerate()
                .filter(|(index, _)| refined.contains(index));
            confirmed.for_each(|(_, coarse)| coarse.notes.extend(notes.iter().cloned()));
            collections.warnings.push(format!(
                "readme instruction confirms package layout: {}",
                instruction.text
            ));
            return true;
        }
        if !refined.is_empty()
        {
            let rescued = runtime_files_left_by_refinement(
                context,
                collections.operations,
                &refined,
                &source,
            );
            let remainders = remainder_game_directory_operations(
                context,
                collections.operations,
                &refined,
                &source,
            );
            drop_refined_operations(
                collections.operations,
                collections.warnings,
                &refined,
                &format!("{source} -> {target}"),
            );
            let configs = plugin_configs_left_by_refinement(
                context,
                &source,
                PlannedTarget {
                    kind: target_kind,
                    root: &target_root,
                },
            );
            collections.operations.extend(rescued);
            collections.operations.extend(remainders);
            collections.operations.extend(configs);
        }
        else
        {
            // Same source, different destination: trust the package's
            // component routing over prose.
            let placed = collections.operations[overlapping[0]].target_root.clone();
            let placed = placed
                .strip_prefix(&context.options.game_root)
                .map(|relative| relative.display().to_string())
                .unwrap_or_else(|_| placed.display().to_string());
            collections.warnings.push(format!(
                "readme instruction skipped: package layout sends {source} to {placed} instead of {target}: {}",
                instruction.text
            ));
            return false;
        }
    }
    collections.operations.push(InstallOperation {
        source_root: source,
        target_kind,
        target_root,
        file_count: stats.file_count,
        total_bytes: stats.total_bytes,
        notes,
        optional: conditional,
    });
    collections
        .warnings
        .push(format!("readme instruction applied: {}", instruction.text));
    return true;
}

/// True when two package-relative sources cover any of the same files: equal
/// paths, a parent/child pair, or either source naming the whole package.
fn has_source_overlap(left: &str, right: &str) -> bool
{
    let left = normalize_path(left).trim_end_matches('/').to_ascii_lowercase();
    let right = normalize_path(right).trim_end_matches('/').to_ascii_lowercase();
    let root_covers_everything = |source: &str| source.is_empty() || source == ".";
    if root_covers_everything(&left) || root_covers_everything(&right)
    {
        return true;
    }
    return left == right
        || left.starts_with(&format!("{right}/"))
        || right.starts_with(&format!("{left}/"));
}

/// Remove the other candidate placements of a source the readme names as one
/// destination: the same folder cannot be both mirrored to the game root and
/// sandboxed under the loader when the author says where it goes.
fn drop_alternative_source_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    keep_root: &Path,
)
{
    operations.retain(|operation| {
        if !is_same_source_root(&operation.source_root, source)
            || is_same_target_root(&operation.target_root, keep_root)
        {
            return true;
        }
        warnings.push(format!(
            "readme instruction consolidates {source}: dropped an alternative placement to {}",
            operation.target_root.display()
        ));
        return false;
    });
}

/// A confirmed author folder root absorbs the finer splits inside it whose
/// destination differs; the folder copy already carries those files.
fn absorb_refined_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    target_root: &Path,
)
{
    let absorbed: Vec<usize> = operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| {
            is_strictly_contained_by_source(source, &operation.source_root)
                && !is_same_target_root(&operation.target_root, target_root)
        })
        .map(|(candidate_index, _)| candidate_index)
        .collect();
    if absorbed.is_empty()
    {
        return;
    }
    drop_refined_operations(
        operations,
        warnings,
        &absorbed,
        &format!("the author's folder root {source}"),
    );
}

/// Remove the coarse operations a more specific readme instruction replaces,
/// reporting each removal so the plan explains why it changed.
/// Whether an operation's payload lies inside the author's named folder: it is
/// the folder, a child of it, or a parent whose candidate files all sit under
/// the folder (a language wrapper around the folder's own files).
fn is_operation_payload_within_folder(
    operation_source: &str,
    folder: &str,
    candidates: &[InstallCandidate],
) -> bool
{
    if is_same_source_root(operation_source, folder)
        || is_strictly_contained_by_source(folder, operation_source)
    {
        return true;
    }
    if !is_strictly_contained_by_source(operation_source, folder)
    {
        return false;
    }
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| is_same_source_root(&candidate.source_root, operation_source))
    else
    {
        return false;
    };
    return candidate
        .file_paths
        .iter()
        .all(|path| is_path_under_folder(&normalize_path(path), folder));
}
