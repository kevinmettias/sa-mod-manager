/// The name an ordering line actually gives ("Load after Proper Fixes.").
/// Generic continuations ("this", "the game") and missing names yield `None`,
/// so the instruction stays evidence-only.
fn order_target_from_line(line: &str, markers: &[&str]) -> Option<String>
{
    const SEPARATORS: [char; 10] = ['.', ',', ';', '!', '?', '(', ')', '[', ']', ':'];
    for marker in markers
    {
        let Some(index) = order_phrase_index(line, &[*marker]) else {
            continue;
        };
        let tail = line[index + marker.len()..].trim_start_matches([' ', ':', '-', '>']);
        let target = tail
            .split(SEPARATORS)
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches(['\'', '"']);
        if target.is_empty() || target.len() > MATCH_MAX_TARGET_CHARS
        {
            continue;
        }
        let lower = target.to_ascii_lowercase();
        let generic = [
            "this",
            "the game",
            "everything",
            "everything else",
            "all mods",
            "all other mods",
            "other mods",
            "mod loader",
            "cleo",
            "it",
            "them",
        ];
        if generic.contains(&lower.as_str())
        {
            continue;
        }
        return Some(target.to_string());
    }
    return None;
}

pub(crate) fn load_after_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority after", "load after", "loads after"]);
}

pub(crate) fn load_before_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority before", "load before", "loads before"]);
}

/// The ordering target an instruction names: the marker's own line first (so
/// an adjacent ordering sentence in the same paragraph cannot bleed into the
/// name), falling back to the paragraph for readmes that wrap the instruction.
pub(crate) fn load_after_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_after_target_from_line(line).or_else(|| load_after_target_from_line(evidence));
}

pub(crate) fn load_before_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_before_target_from_line(line).or_else(|| load_before_target_from_line(evidence));
}

fn has_skip_install_marker(line: &str) -> bool
{
    return line.contains("do not install")
        || line.contains("dont install")
        || line.contains("do not copy")
        || line.contains("dont copy")
        // Negated placement: "cannot be installed on ModLoader" states where a
        // file must NOT go and must never become a copy root.
        || line.contains("cant be installed")
        || line.contains("can't be installed")
        || line.contains("cannot be installed")
        || line.contains("should not be installed")
        || line.contains("nao pode ser instalado")
        || line.contains("não pode ser instalado")
}

/// Generic modding guidance ("how to install a CLEO mod", "CLEO mods can be
/// installed in either place") describes possibilities, not this package's
/// layout. Treating it as an instruction rewrites real plans, so it is not an
/// instruction at all.
fn has_generic_install_guidance(line: &str) -> bool
{
    return line.contains("how to install")
        || line.contains("install instructions")
        || line.contains("install option")
        || line.contains("installation option")
        // An archive editor's file-picker workflow is not a package copy.
        || line.contains("oiv file")
        || line.contains("package installer")
        || line.contains("reverse manual install")
        // "Extract X to your desktop" edits a game file outside the manager.
        || line.contains("your desktop")
        // An interactive installer's own menu prose is not a step list.
        || line.contains("select your mods")
        || line.contains("typing in the number")
        || line.contains("installation instructions")
        || line.contains("install guide")
        || line.contains("installation guide")
        || line.contains("como instalar")
        || line.contains("when installing a")
        || line.contains("ao instalar")
        || line.contains("can be installed in")
        || line.contains("pode ser instalado")
        || line.contains("prefer to include")
        || line.contains("prefira incluir")
        || line.contains("preferably install")
        // A loader's own description/usage prose teaches how to install *any*
        // mod, not how to install this package: "easy way to install and
        // uninstall your modifications", "the usage is simple", "to install a
        // mod in Mod Loader".
        || line.contains("install and uninstall")
        || line.contains("instalar e desinstalar")
        || line.contains("install a mod")
        || line.contains("instalar um mod")
        || line.contains("usage is simple")
        || line.contains("deseja instalar")
}

fn top_level_or_parent_source(path: &str) -> String
{
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() <= 1
    {
        return ".".to_string();
    }
    return parts[..parts.len().saturating_sub(1).min(1)].join("/");
}

fn shortest_source(roots: BTreeSet<String>) -> Option<String>
{
    return roots
        .into_iter()
        .min_by(|left, right| left.len().cmp(&right.len()).then_with(|| left.cmp(right)))
}

fn has_cleo_mention(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "cleo" })
        || line.contains("cleo folder")
        || line.contains("cleo directory")
        || line.contains("cleo dir")
}

fn has_modloader_mention(line: &str) -> bool
{
    return line.contains("modloader") || line.contains("mod loader") || line.contains("mod-loader");
}

/// Whether a line's "mod loader" can be San Andreas's ModLoader, the folder a
/// `modloader` target means. Other games have no ModLoader: in a GTA V readme
/// the words name Lenny's Mod Loader, and that game maps the target to its
/// root. An install the manager cannot identify is treated as San Andreas.
fn names_sa_modloader(line: &str, adapter: Option<GameAdapterId>) -> bool
{
    return has_modloader_mention(line)
        && adapter.is_none_or(GameAdapterId::has_sa_runtime_mechanics);
}

/// Target strategy for a folder the author places in the game folder: a direct
/// managed copy at the game root, not the bootstrap kind a literal "game root"
/// would select.
const README_PLACEMENT_TARGET_STRATEGY: &str = "game directory (readme placement)";

/// A high-confidence readme sentence that places a named package folder in the
/// game folder outranks the detector's loader mirror for that same folder: the
/// author has said where the folder goes. Only the mirror is replaced — a
/// component split that routes files somewhere specific keeps its routing, and
/// a sentence below the auto threshold changes nothing.
fn apply_readme_placement_instructions(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let placements: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction.target.as_deref() == Some("."))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if placements.is_empty()
    {
        return;
    }
    // Only a folder the detector mirrored into the loader needs correcting; a
    // folder already placed elsewhere agrees with the author.
    let mirrored_sources: BTreeSet<String> = report
        .install_candidates
        .iter()
        .filter(|candidate| candidate.target_strategy.contains("modloader"))
        .map(|candidate| normalize_path(&candidate.source_root).to_ascii_lowercase())
        .filter(|source| placements.contains(source))
        .collect();
    if mirrored_sources.is_empty()
    {
        return;
    }
    // The sentence places the whole folder, so its split candidates (one for
    // the ASI, one for a config, ...) collapse into one folder root. Otherwise
    // the split copies only the recognised files and leaves the rest behind.
    let mut merged: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut kept = Vec::new();
    for candidate in std::mem::take(&mut report.install_candidates)
    {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        if !mirrored_sources.contains(&source)
        {
            kept.push(candidate);
            continue;
        }
        let entry = merged.entry(source).or_insert_with(|| InstallCandidate {
            source_root: candidate.source_root.clone(),
            target_strategy: String::new(),
            file_count: 0,
            total_bytes: 0,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: Vec::new(),
        });
        entry.component_paths.extend(candidate.component_paths);
        entry.notes.extend(candidate.notes);
        entry.file_paths.extend(candidate.file_paths);
    }
    let mut placed = Vec::new();
    for (_, mut candidate) in merged
    {
        candidate.target_strategy = README_PLACEMENT_TARGET_STRATEGY.to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        let source_path = normalize_path(&candidate.source_root);
        candidate.file_paths = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| normalize_path(&entry.path))
            .filter(|path| {
                path_is_under_source(path, &source_path) && !is_runtime_payload_path(path)
            })
            .collect();
        candidate.file_count = candidate.file_paths.len();
        candidate.total_bytes = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| !is_runtime_payload_path(&normalize_path(&entry.path)))
            .filter(|entry| path_is_under_source(&normalize_path(&entry.path), &source_path))
            .map(|entry| entry.size)
            .sum();
        placed.push(candidate.source_root.clone());
        kept.push(candidate);
    }
    report.install_candidates = kept;
    placed.sort();
    report.context_hints.insert(format!(
        "readme places {} in the game folder; the loader mirror was dropped",
        placed.join(", ")
    ));
}

fn path_is_under_source(path: &str, source: &str) -> bool
{
    let path = path.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    return path == source || path.starts_with(&format!("{source}/"));
}

/// Loader proxies and game executables are runtime content a run never copies;
/// keeping them out of the merged candidate's file list also keeps the folder
/// root out of the bootstrap kind.
fn is_runtime_payload_path(path: &str) -> bool
{
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|known| *known == name)
        || crate::constants::game_executable_names()
            .iter()
            .any(|known| *known == name);
}

/// A translation container's immediate language folders are the choices. One
/// candidate for the whole container would copy
/// `cleo_text/<language>/file`, but CLEO reads text files flat, so split the
/// container into one candidate per language; each is an option and copies
/// its own files directly into the target.
fn split_translation_container_candidates(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let container_keys: Vec<String> = roots
        .iter()
        .filter(|(_, candidate)| {
            normalize_path(&candidate.source_root)
                .rsplit('/')
                .next()
                .is_some_and(is_translation_folder_name)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in container_keys
    {
        let Some(candidate) = roots.remove(&key) else {
            continue;
        };
        let container = normalize_path(&candidate.source_root);
        let children = translation_language_folders(entries, &container);
        if children.len() < MATCH_MIN_CHILDREN
        {
            roots.insert(key, candidate);
            continue;
        }
        // The language folders are the choices; the container itself no
        // longer names a source, so it does not belong in the option list.
        state
            .option_roots
            .retain(|option| !option.eq_ignore_ascii_case(&container));
        for child in children
        {
            let files = candidate
                .file_paths
                .iter()
                .filter(|path| path_is_under_source(&normalize_path(path), &child))
                .cloned()
                .collect::<Vec<_>>();
            if files.is_empty()
            {
                continue;
            }
            let (file_count, total_bytes) = entries
                .iter()
                .filter(|entry| !entry.is_dir)
                .filter(|entry| path_is_under_source(&normalize_path(&entry.path), &child))
                .fold((0usize, 0u64), |(count, bytes), entry| {
                    (count + 1, bytes + entry.size)
                });
            let mut notes = candidate.notes.clone();
            notes.insert(format!("language folder of {container}"));
            roots.insert(
                child.clone(),
                InstallCandidate {
                    source_root: child.clone(),
                    target_strategy: candidate.target_strategy.clone(),
                    file_count,
                    total_bytes,
                    component_paths: candidate.component_paths.clone(),
                    notes,
                    file_paths: files,
                },
            );
            state.option_roots.insert(child);
        }
    }
}

/// The immediate child folders of a translation container that hold files.
fn translation_language_folders(entries: &[PackageEntry], container: &str) -> BTreeSet<String>
{
    let container_parts: Vec<&str> = container.split('/').filter(|part| !part.is_empty()).collect();
    let mut folders = BTreeSet::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() <= container_parts.len()
        {
            continue;
        }
        let shares_container = parts
            .iter()
            .zip(&container_parts)
            .all(|(part, container)| part.eq_ignore_ascii_case(container));
        if !shares_container
        {
            continue;
        }
        folders.insert(parts[..container_parts.len() + 1].join("/"));
    }
    return folders;
}

/// When a package's readme names exactly one source folder with high
/// confidence, that folder is the author's install even if the shared-payload
/// heuristic grouped it with a sibling as an alternative (a base pack beside a
/// one-model alternate). A package whose readme names several sources may
/// genuinely describe choices, so its option groups are left alone.
fn apply_readme_author_sources(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let sources: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction_names_a_quoted_source(instruction))
        .filter(|instruction| !instruction_lists_alternatives(&instruction.text))
        .filter(|instruction| !instruction_mentions_optional_content(&instruction.text))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if sources.is_empty()
    {
        return;
    }
    // The author's named folder is the install; option groups that are the
    // folder itself or live inside it are alternatives of its contents, not of
    // the folder as a whole.
    report.option_groups.retain(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        return !sources.iter().any(|source| {
            return option == *source || option.starts_with(&(source.clone() + "/"));
        });
    });
}

/// A sentence offering optional content ("optional urbanizations", Portuguese
/// "opcionais", an "extras" folder) is a choice, not the package install; its
/// quoted source must not be taken out of the option list.
fn instruction_mentions_optional_content(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return [" optional", " opcional", " opcionais", " extras", " extra ", " bonus", " bônus", " choose", " escolha", " elige", " select one"]
        .iter()
        .any(|word| lowered.contains(word));
}

/// A sentence choosing between quoted alternatives ("Extract the "2K" or "4K"
/// folder") must keep the alternative grouping; an "and" list is cumulative
/// ("Extract the "CLEO" and "modloader" folders to your GTA SA folder").
fn instruction_lists_alternatives(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return lowered.contains(" or ") || lowered.contains(" ou ");
}

/// Whether the sentence explicitly quotes the folder it names. Prose that
/// describes choices ("options (Waxed or Pubic Hair)") can also resolve to one
/// source at high confidence; only an explicit, quoted folder instruction is
/// strong enough to override the alternative grouping.
fn instruction_names_a_quoted_source(instruction: &ReadmeInstruction) -> bool
{
    let Some(source) = instruction.source.as_deref() else {
        return false;
    };
    let name = file_name(&source.to_ascii_lowercase()).to_string();
    let wanted = name_words(&name);
    return quoted_spans_in_text(&instruction.text)
        .iter()
        .any(|quoted| name_words(&quoted.to_ascii_lowercase()) == wanted);
}

/// Within one install target, a candidate whose files overlap another's but
/// that ships fewer files is an overlay (an alternate texture beside the base
/// pack). Operations apply in candidate order, so an overlay must run after
/// the pack it overlays; otherwise the base overwrites the chosen overlay's
/// file.
fn order_overlay_candidates(candidates: &mut [InstallCandidate])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate()
    {
        for other in candidates.iter().skip(index + 1)
        {
            if candidate.target_strategy != other.target_strategy
            {
                continue;
            }
            if shared_relative_files(candidate, other) == 0
            {
                continue;
            }
            let smaller = match candidate.file_count.cmp(&other.file_count)
            {
                std::cmp::Ordering::Less => candidate,
                std::cmp::Ordering::Greater => other,
                std::cmp::Ordering::Equal => continue,
            };
            overlays.insert(smaller.source_root.to_ascii_lowercase());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    candidates.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root.to_ascii_lowercase());
        let right_overlay = overlays.contains(&right.source_root.to_ascii_lowercase());
        return left_overlay.cmp(&right_overlay);
    });
}

fn shared_relative_files(left: &InstallCandidate, right: &InstallCandidate) -> usize
{
    let left_files: BTreeSet<String> = left
        .file_paths
        .iter()
        .map(|path| relative_to_source(path, &left.source_root))
        .collect();
    return right
        .file_paths
        .iter()
        .filter(|path| {
            let relative = relative_to_source(path, &right.source_root);
            left_files.contains(&relative)
        })
        .count();
}

fn relative_to_source(path: &str, source: &str) -> String
{
    let path = normalize_path(path);
    let source = normalize_path(source);
    let relative = path
        .strip_prefix(&(source.clone() + "/"))
        .unwrap_or(&path);
    return relative.to_ascii_lowercase();
}

struct GameTreeMirror
{
    source: String,
    strategy: String,
    component: Option<Component>,
}

/// A path below a variant root that mirrors the game tree
/// ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"): the copy source is the
/// tree's own folder so `Urbanize/…` stays under CLEO. A tree folder at the
/// package root is not a mirror (index 0).
fn game_tree_mirror(path: &str) -> Option<GameTreeMirror>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate()
    {
        if index == 0
        {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        let (strategy, component, include_segment) = match lower.as_str()
        {
            "cleo" => ("cleo", Some(Component::Cleo), true),
            "modloader" => ("modloader", None, true),
            "data" | "models" | "text" | "anim" | "audio" => (".", None, false),
            _ => continue,
        };
        let source = if include_segment
        {
            parts[..=index].join("/")
        }
        else
        {
            parts[..index].join("/")
        };
        return Some(GameTreeMirror {
            source,
            strategy: strategy.to_string(),
            component,
        });
    }
    return None;
}
