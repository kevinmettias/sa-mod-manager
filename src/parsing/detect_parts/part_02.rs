
/// A loose override file the adapter's game loads from its install folder
/// (Saints Row's `.xtbl`/`.str2_pc`/`.asm_pc`). The file itself is the source
/// at the package's top level; inside a payload folder the folder is, so the
/// planner copies just that content and sibling delivery folders stay
/// mutually exclusive options.
fn detect_loose_content_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let adapter = detection.adapter?;
    let extensions = adapter.loose_content_extensions();
    if extensions.is_empty()
    {
        return None;
    }
    let extension = detection.lower.rsplit_once('.')?.1;
    if !extensions.contains(&extension)
    {
        return None;
    }
    let source_root = loose_content_source_root(detection.original_parts);
    let component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    notes.insert(format!(
        "Loose .{extension} override; the game loads it from the install folder"
    ));
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "loose content",
        },
        detection.size,
        metadata,
    ));
}

/// The file for a top-level loose override (beside the package wrapper or at
/// the package root), or the containing folder for nested payloads.
fn loose_content_source_root(parts: &[&str]) -> String
{
    if parts.len() <= MIN_PATH_PARTS
    {
        return parts.join("/");
    }
    return parts[..parts.len() - 1].join("/");
}

fn detect_game_directory_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let parts = detection.parts;
    if has_known_game_directory(parts, detection.adapter)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::ModLoaderContent);
        let source_root = root_before_known_game_directory(path, detection.adapter);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root: &source_root,
                target: "modloader/<mod>",
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// Whether a path segment names a known game directory. These names are SA
/// vocabulary; GTA IV/V game trees start with `common`/`pc`/`update`/`x64`, so
/// a top-level `Data/` there is tool data, not a mod tree. Nested segments
/// (`update/common/data/…`) still count for every adapter.
fn has_known_game_directory(parts: &[&str], adapter: Option<GameAdapterId>) -> bool
{
    if loose_game_folder_start(parts, adapter).is_some()
    {
        return true;
    }
    let gta_iv_or_v = adapter
        .map(|adapter| adapter.is_game_directories_below_root_only())
        .unwrap_or(false);
    return parts.iter().enumerate().any(|(index, part)| {
        if gta_iv_or_v && index == 0
        {
            return false;
        }
        matches!(
            *part,
            "data" | "models" | "text" | "anim" | "audio" | "movies" | "scripts" | "txd"
        )
    });
}

fn root_before_known_game_directory(path: &str, adapter: Option<GameAdapterId>) -> String
{
    let gta_iv_or_v = adapter
        .map(|adapter| adapter.is_game_directories_below_root_only())
        .unwrap_or(false);
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // A loose game folder (GTA IV's `pc/textures`) keeps the tree it starts:
    // the source runs through its first folder, which the game's overlay maps.
    let lower_parts: Vec<String> = parts.iter().map(|part| part.to_ascii_lowercase()).collect();
    let lower_refs: Vec<&str> = lower_parts.iter().map(String::as_str).collect();
    if let Some(start) = loose_game_folder_start(&lower_refs, adapter)
    {
        return parts.get(..=start).map_or_else(|| path.to_string(), |tree| tree.join("/"));
    }
    for (idx, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        if gta_iv_or_v && idx == 0
        {
            continue;
        }
        if matches!(
            lower.as_str(),
            "data" | "models" | "text" | "anim" | "audio" | "movies" | "scripts" | "txd"
        )
        {
            if idx == 0
            {
                return ".".to_string();
            }
            return parts[..idx].join("/");
        }
    }
    return top_install_root(path).to_string();
}

/// A file inside the adapter's loose overlay folder (GTA IV `update/`) is a
/// copy into that folder: the overlay loads replacement files and whole `.img`
/// archives as they are, so an uncovered `.img`/`.wtd` there is not an OpenIV
/// step. Only files no game-tree detector claimed reach this rule, so
/// `update/common/data/...` keeps its existing root. The source is the
/// containing folder (or the file itself when it sits directly in the overlay
/// folder), so the planner keeps the tree below `update/` and a copy never
/// widens to the whole overlay. An OpenIV package or a binary patch there is
/// still a tool step.
fn detect_loose_overlay_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let adapter = detection.adapter?;
    let folder = adapter.loose_overlay_folder()?;
    let file_index = detection.parts.len().checked_sub(1)?;
    let overlay_index = detection.parts.iter().position(|part| *part == folder)?;
    if overlay_index >= file_index
    {
        return None;
    }
    let extension = detection
        .lower
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("");
    if adapter.is_tool_step_extension(extension)
    {
        return None;
    }
    let directly_in_overlay = overlay_index + 1 == file_index;
    let source_end = if directly_in_overlay
    {
        detection.original_parts.len()
    }
    else
    {
        file_index
    };
    let source_root = detection.original_parts[..source_end].join("/");
    let mut notes = BTreeSet::new();
    notes.insert(format!(
        "Loose {folder}/ overlay content; the game loads it, whole archives included, from there"
    ));
    let metadata = CandidateMetadata {
        component_paths: BTreeSet::new(),
        notes,
    };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "loose overlay",
        },
        detection.size,
        metadata,
    ));
}

fn detect_img_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("gta3.img/") || lower.ends_with(".dff") || lower.ends_with(".txd")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::ImgReplacement);
        // Mod Loader's std.stream injects loose DFF/TXD from the mod folder into
        // the correct archive automatically, so the default is the sandbox root;
        // a `gta3.img/` subfolder is only needed to pin a specific archive.
        let note = "Loose DFF/TXD load from the Mod Loader mod folder — std.stream routes them into the right archive; no gta3.img subfolder needed".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "modloader/<mod>",
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// A loose data file the loader reads by name (`handling.cfg`, `vehicles.ide`).
/// Like a loose `.dff`, it loads from the mod's ModLoader folder wherever it
/// sits, so a handling mod shipping a bare `handling.cfg` is installable
/// content, not a manual placement.
fn detect_loader_data_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let adapter = detection.adapter?;
    if !adapter.is_loose_loader_data_file(detection.lower)
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let mut notes = BTreeSet::new();
    notes.insert("Loose data file; ModLoader's std.data reads it by name from the mod folder".to_string());
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: top_install_root(detection.path),
            target: "modloader/<mod>",
        },
        detection.size,
        metadata,
    ));
}

fn detect_script_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    if lower.ends_with(".scm") || lower.ends_with("script.img")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::ScriptData);
        let note = "Main script replacements conflict heavily with mission/story mods".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "modloader/<mod>/data/script",
            },
            size,
            metadata,
        ));
    }

    return None;
}

/// Sentence-style conditional folders ("If you also use X add this ->") ship
/// content that applies only with another mod; it must never install by
/// default, and it is not an alternative to the main payload.
pub(crate) fn is_conditional_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with("if ")
        || lower.contains("add this if")
        || lower.contains("only if");
}

pub(crate) fn detect_option_group(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (idx, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        let is_option = is_conditional_folder_name(&lower)
            || is_superseded_folder_name(&lower)
            || is_translation_folder_name(&lower)
            || lower.contains("option")
            || lower.contains("settings")
            || lower.contains("recommended")
            || lower.contains("bonus")
            || lower.contains("compatibility")
            || has_extra_names(&lower)
            || lower == "en"
            || lower == "pt";

        if is_option
        {
            let part_count = parts.len();
            let depth =
                // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
                if lower == "optionals" || lower == "(optionals)" || lower == "en" || lower == "pt"
                {
                    (idx + DETECTION_OFFSET).min(part_count)
                }
                else
                {
                    (idx + 1).min(part_count)
                };
            if depth > 0
            {
                let option_group = parts[..depth].join("/");
                return Some(option_group);
            }
        }
    }
    return None;
}

/// Whether a lowercased folder name speaks of extras (`Extras`, `ExtraFiles`,
/// `[Extra]`). "Extract to GTA SA folder" is the payload's wrapper, not an
/// extra, though it contains the word.
fn has_extra_names(lower: &str) -> bool
{
    return lower
        .match_indices("extra")
        .any(|(index, word)| !lower[index + word.len()..].starts_with("ct"));
}

struct DetectedInstallTarget<'a>
{
    source_root: &'a str,
    target: &'a str,
}

fn component_root(path: &str) -> &str
{
    let trimmed = path.trim_matches('/');
    if let Some((parent, _name)) = trimmed.rsplit_once('/')
    {
        if parent.is_empty()
        {
            return trimmed;
        }
        return parent;
    }
    return trimmed;
}

fn install_candidate_from_detection(
    install_target: DetectedInstallTarget<'_>,
    size: u64,
    metadata: CandidateMetadata,
) -> InstallCandidate
{
    let source_root = install_target.source_root;
    let target = install_target.target;
    return InstallCandidate {
        source_root: source_root.trim_matches('/').to_string(),
        target_strategy: target.to_string(),
        file_count: 1,
        total_bytes: size,
        component_paths: metadata.component_paths,
        notes: metadata.notes,
        file_paths: Vec::new(),
    };
}

fn top_install_root(path: &str) -> &str
{
    return path.split('/').find(|part| !part.is_empty()).unwrap_or(path);
}

/// Where in a path's (lower-case) segments one of the adapter's loose game
/// folders starts, at any depth below a wrapper. A path inside the adapter's
/// loose overlay folder (GTA IV's `update/`) is that overlay's, not the
/// game folder's.
fn loose_game_folder_start(parts: &[&str], adapter: Option<GameAdapterId>) -> Option<usize>
{
    let adapter = adapter?;
    let overlay = adapter.loose_overlay_folder();
    let start = adapter.loose_game_folders().iter().find_map(|folder| {
        let segments: Vec<&str> = folder.split('/').collect();
        return parts.windows(segments.len()).position(|window| window == segments.as_slice());
    })?;
    let in_overlay = parts.get(..start).is_some_and(|before| before.iter().any(|part| Some(*part) == overlay));
    return (!in_overlay).then_some(start);
}

#[cfg(test)]
include!("part_03_tests.rs");
#[cfg(test)]
mod detect_conditional_tests;
