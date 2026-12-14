use crate::prelude::*;

/// A detection drops two wrapper path parts.
const DETECTION_OFFSET: usize = 2;
const MIN_PATH_PARTS: usize = 2;

pub(crate) fn detect_install_candidate(
    path: &str,
    size: u64,
    adapter: Option<GameAdapterId>,
) -> Option<InstallCandidate>
{
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    if parts.is_empty()
    {
        return None;
    }

    let original_parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let detection = CandidateDetection {
        path,
        lower: &lower,
        parts: &parts,
        original_parts: &original_parts,
        size,
        adapter,
    };
    // The runtime layer is checked first: `modloader.asi` is the loader an ASI
    // loader must find at the game root, not content for the `modloader/` tree
    // it creates. Nested mod ASIs are not named `modloader.asi`, so they still
    // route to loader content below.
    let mut candidate = detect_loader_proxy_candidate(&detection)
        .or_else(|| detect_modloader_candidate(&detection))
        .or_else(|| detect_cleo_plugin_candidate(&detection))
        .or_else(|| detect_cleo_modules_candidate(&detection))
        .or_else(|| detect_cleo_saves_candidate(&detection))
        .or_else(|| detect_cleo_text_candidate(&detection))
        .or_else(|| detect_cleo_candidate(&detection))
        .or_else(|| detect_asi_candidate(&detection))
        .or_else(|| detect_scripts_candidate(&detection))
        .or_else(|| detect_archive_file_candidate(&detection))
        .or_else(|| detect_plugin_config_candidate(&detection))
        .or_else(|| detect_loose_content_candidate(&detection))
        .or_else(|| detect_game_directory_candidate(&detection))
        .or_else(|| detect_loose_overlay_candidate(&detection))
        .or_else(|| detect_img_candidate(&detection))
        .or_else(|| detect_loader_data_candidate(&detection))
        .or_else(|| detect_script_candidate(&detection))?;
    // Recorded here, once, so every detector contributes its file to the
    // candidate without each constructor repeating the plumbing.
    candidate.file_paths.push(path.to_string());
    return Some(candidate);
}

/// A loader or proxy DLL shipped at the package root is the runtime layer, not
/// mod content. Surfacing it as its own candidate (target strategy "game root"
/// => bootstrap kind) keeps it out of ordinary materialization while still
/// reporting that the package needs an explicit bootstrap step.
fn detect_loader_proxy_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if detection.parts.len() != 1
    {
        return None;
    }
    let name = detection.parts[0];
    if !crate::constants::loader_proxy_file_names().contains(&name)
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::Asi);
    let mut notes = BTreeSet::new();
    notes.insert(
        "Loader/proxy runtime file is part of the game runtime; install it only as an explicit bootstrap step"
            .to_string(),
    );
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: detection.path,
            target: "game root",
        },
        detection.size,
        metadata,
    ));
}

fn detect_modloader_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    // The ModLoader tree can sit under wrapper folders ("To copy to game
    // folder", an author folder, a locale folder). Find the overlay wherever it
    // starts so its contents are not flattened or nested twice.
    if let Some(index) = detection.parts.iter().position(|part| is_modloader_segment(part))
    {
        if index == 0
        {
            return Some(modloader_content_candidate(detection));
        }
        return Some(nested_modloader_content_candidate(detection, index));
    }
    if detection.lower.ends_with(".asi") && detection.lower.contains("modloader")
    {
        return Some(modloader_runtime_candidate(detection));
    }
    return None;
}

/// A folder naming the ModLoader tree may be phrased (`to modloader`, `put in
/// Mod Loader`), not only be the bare word. A whole-token match keeps unrelated
/// names such as `ModLoaderAlternative` from being mistaken for the tree.
fn is_modloader_segment(part: &str) -> bool
{
    if part == "modloader"
    {
        return true;
    }
    return part
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| token == "modloader");
}

fn modloader_content_candidate(detection: &CandidateDetection) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let notes = BTreeSet::new();
    let source_root = modloader_content_source_root(detection);
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "modloader content",
        },
        detection.size,
        metadata,
    );
}

fn modloader_content_source_root(detection: &CandidateDetection) -> String
{
    if detection.original_parts.len() > 1
    {
        return format!(
            "{}/{}",
            detection.original_parts[0], detection.original_parts[1]
        );
    }
    return detection
        .original_parts
        .first()
        .copied()
        .unwrap_or(detection.path)
        .to_string();
}

fn nested_modloader_content_candidate(
    detection: &CandidateDetection,
    index: usize,
) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let notes = BTreeSet::new();
    // Keep the mod folder immediately under `modloader` when there is one; the
    // planner prefixes its own package folder, so the mod lands as
    // modloader/<package>/<contents>.
    let end = (index + DETECTION_OFFSET).min(detection.original_parts.len());
    let source_root = detection.original_parts[..end].join("/");
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "modloader content",
        },
        detection.size,
        metadata,
    );
}

fn modloader_runtime_candidate(detection: &CandidateDetection) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoader);
    let notes = BTreeSet::new();
    // The runtime candidate is the .asi file itself, even inside a wrapper
    // folder; copying the wrapper to the game root would move unrelated files.
    let source_root = if detection.original_parts.len() > 1
    {
        detection.path
    }
    else
    {
        detection
            .original_parts
            .first()
            .copied()
            .unwrap_or(detection.path)
    };
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            target: "game root",
        },
        detection.size,
        metadata,
    );
}

fn detect_cleo_plugin_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    let parts = detection.parts;
    if lower.ends_with(".cleo") || parts.contains(&"cleo_plugins")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoPlugin);
        let note = "CLEO5 plugin module; loads from CLEO/cleo_plugins".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "CLEO/cleo_plugins",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn detect_cleo_modules_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let parts = detection.parts;
    if parts.contains(&"cleo_modules")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoModules);
        let note =
            "CLEO script module; loads from CLEO/cleo_modules (the modules: path)".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "CLEO/cleo_modules",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn detect_cleo_saves_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let parts = detection.parts;
    if parts.contains(&"cleo_saves")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoSaves);
        let note = "CLEO save data is runtime-generated user data; shipping it in a mod can overwrite the player's own saves".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "CLEO/cleo_saves",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn detect_cleo_text_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    let parts = detection.parts;
    if lower.ends_with(".fxt") || parts.contains(&"cleo_text")
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::CleoText);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "CLEO/cleo_text",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn detect_cleo_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    let parts = detection.parts;
    if parts[0] == "cleo" || has_cleo_script_extension(lower)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Cleo);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "CLEO or game root",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn detect_asi_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    if lower.ends_with(".asi")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::Asi);
        // Mod Loader's std.asi loads .asi/.cleo/.dll (and CLEO scripts) straight
        // from a mod folder, so an ASI can live in the game root beside a loader,
        // or self-contained inside a modloader/<mod> sandbox.
        let note = "ASI loads from the game root (with an ASI loader) or directly from a modloader/<mod> folder via Mod Loader's std.asi".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "game root or modloader/<mod>",
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// ScriptHookDotNet scripts (`MyScript.net.dll`) load from the game's script
/// folder, not from beside the executable; they are a single-file candidate so
/// the plan can route them there.
fn detect_scripts_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !detection.lower.ends_with(".net.dll")
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::Scripts);
    let mut notes = BTreeSet::new();
    notes.insert(
        "ScriptHookDotNet script (.net.dll) loads from the scripts/ folder".to_string(),
    );
    let source_root = component_root(detection.path);
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            target: "scripts folder",
        },
        detection.size,
        metadata,
    ));
}

/// Wholesale archive files a package replaces (`.vpp_pc`) are a real install
/// target: the file is copied with a journal/backup after review approval. The
/// containing folder is kept, so `packfiles/pc/x.vpp_pc` stays there.
fn detect_archive_file_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !detection.lower.ends_with(".vpp_pc")
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ImgReplacement);
    let mut notes = BTreeSet::new();
    notes.insert(
        "Wholesale archive replacement; requires review and is backed up before the run"
            .to_string(),
    );
    let source_root = component_root(detection.path);
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            // Not "game root": that maps to the bootstrap kind, which runs never
            // execute. An archive file is a managed direct copy.
            target: "archive file",
        },
        detection.size,
        metadata,
    ));
}

fn detect_plugin_config_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    if lower.ends_with(".ini") && is_plugin_config_candidate(lower)
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::Asi);
        let note = "Config file should stay beside its matching ASI/plugin".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: "same target as plugin",
            },
            size,
            metadata,
        ));
    }
    return None;
}

fn is_plugin_config_candidate(lower: &str) -> bool
{
    return lower.contains("streaming")
        || lower.contains("skygfx")
        || lower.contains("mixsets")
        || lower.contains("silentpatch")
        || lower.contains("crashinfo")
        || lower.contains("limit")
        || lower.contains("ola");
}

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
/// Fixture values: the detected install candidate is what this names.
const SAMPLE_FILE_BYTES: u64 = 100;
#[cfg(test)]
mod tests
{
    use super::*;


    #[test]
    fn cleo5_script_and_compat_scripts_route_to_cleo()
    {
        for path in cleo5_script_and_compat_scripts_route_to_cleo_cases()
        {
            assert_eq!(
                component_paths(path),
                BTreeSet::from([Component::Cleo]),
                "{path} should be a CLEO script"
            );
        }
    }


    /// Cases for `cleo5_script_and_compat_scripts_route_to_cleo`, declared apart from the logic that reads them.
    fn cleo5_script_and_compat_scripts_route_to_cleo_cases() -> Vec<&'static str>
    {
        return vec!["cleo/speedo.cs", "cleo/legacy.cs4", "cleo/older.cs3"];
    }
    #[test]
    fn a_cleo_config_beside_its_script_joins_the_cleo_root()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cleo-config-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(source.join("Interface HD").join("cleo"))
            .expect("create fixture");
        std::fs::create_dir_all(source.join("Interface HD").join("data"))
            .expect("create fixture");
        std::fs::write(
            source
                .join("Interface HD")
                .join("cleo")
                .join("Enhance ParticleTXD (Junior_Djjr).cs"),
            b"script",
        )
        .expect("write fixture");
        std::fs::write(
            source
                .join("Interface HD")
                .join("cleo")
                .join("Enhance ParticleTXD.ini"),
            b"[settings]\n",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Interface HD").join("data").join("fonts.dat"),
            b"data",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let cleo: Vec<&crate::prelude::InstallCandidate> = report
            .install_candidates
            .iter()
            .filter(|candidate| candidate.source_root == "Interface HD/cleo")
            .collect();
        assert_eq!(
            cleo.len(),
            1,
            "one CLEO root, not a folder plus a config root"
        );
        assert!(cleo[0].component_paths.contains(&Component::Cleo));
        assert!(
            cleo[0]
                .file_paths
                .iter()
                .any(|path| path.ends_with("Enhance ParticleTXD.ini")),
            "the config belongs to the CLEO root: {:?}",
            cleo[0].file_paths
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn the_mod_loader_distribution_installs_into_the_loader_folder()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-loader-dist-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(source.join("modloader").join(".data").join("plugins"))
            .expect("create fixture");
        std::fs::write(source.join("modloader.asi"), b"loader").expect("write fixture");
        std::fs::write(
            source
                .join("modloader")
                .join(".data")
                .join("plugins")
                .join("std.data.dll"),
            b"plugin",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("modloader").join(".data").join("modloader.ini.0"),
            b"[config]\n",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Then just extract *modloader.asi* and *modloader* folder into your game directory.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            !report
                .install_candidates
                .iter()
                .any(|candidate| candidate
                    .source_root
                    .to_ascii_lowercase()
                    .starts_with("modloader/")),
            "the loader's own .data is not a mod sandbox"
        );
        let loader = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root.eq_ignore_ascii_case("modloader"))
            .expect("one runtime tree");
        assert_eq!(loader.target_strategy, "loader root");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let tree = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "modloader")
            .expect("the loader tree operation");
        assert_eq!(tree.target_root, game.join("modloader"));
        assert!(
            tree.notes
                .iter()
                .any(|note| note.contains("readme evidence")),
            "the author's sentence confirms the global target: {:?}",
            tree.notes
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn cleo_modules_and_saves_route_to_their_own_components()
    {
        let modules = component_paths("cleo/cleo_modules/shared.txt");
        assert!(
            modules.contains(&Component::CleoModules),
            "cleo_modules file should be a CLEO module, got {modules:?}"
        );
        assert!(!modules.contains(&Component::Cleo));

        let saves = component_paths("cleo/cleo_saves/slot1.sav");
        assert!(
            saves.contains(&Component::CleoSaves),
            "cleo_saves file should be CLEO save data, got {saves:?}"
        );
        assert!(!saves.contains(&Component::Cleo));
    }


    #[test]
    fn cleo_plugin_routes_to_plugin_component_not_script()
    {
        // A .cleo plugin, whether loose or already under cleo_plugins/.
        for path in cleo_plugin_routes_to_plugin_component_not_script_cases()
        {
            let found = component_paths(path);
            assert!(
                found.contains(&Component::CleoPlugin),
                "{path} should be a CLEO plugin, got {found:?}"
            );
            assert!(
                !found.contains(&Component::Cleo),
                "{path} must not also be a plain CLEO script"
            );
        }
    }


    /// Cases for `cleo_plugin_routes_to_plugin_component_not_script`, declared apart from the logic that reads them.
    fn cleo_plugin_routes_to_plugin_component_not_script_cases() -> Vec<&'static str>
    {
        return vec!["cleo/SA.IniFiles.cleo", "cleo/cleo_plugins/SA.Audio.cleo"];
    }

    #[test]
    fn text_key_and_cleo_text_folder_route_to_cleo_text()
    {
        for path in text_key_and_cleo_text_folder_route_to_cleo_text_cases()
        {
            assert_eq!(
                component_paths(path),
                BTreeSet::from([Component::CleoText]),
                "{path} should be CLEO text"
            );
        }
    }


    /// Cases for `text_key_and_cleo_text_folder_route_to_cleo_text`, declared apart from the logic that reads them.
    fn text_key_and_cleo_text_folder_route_to_cleo_text_cases() -> Vec<&'static str>
    {
        return vec!["cleo/cleo_text/string_list.fxt", "cleo_text/lang.fxt", "loose.fxt",];
    }
    #[test]
    fn modloader_tree_is_found_below_wrapper_folders()
    {
        let candidate = detect_install_candidate(
            "Author Pack/To copy to game folder/modloader/My Mod/data/handling.cfg",
            SAMPLE_FILE_BYTES,
            None,
        )
        .expect("a nested modloader tree is still ModLoader content");
        assert_eq!(
            candidate.source_root,
            "Author Pack/To copy to game folder/modloader/My Mod"
        );
        assert_eq!(candidate.target_strategy, "modloader content");
        assert!(candidate.component_paths.contains(&Component::ModLoaderContent));
    }

    #[test]
    fn loader_proxy_dll_at_the_package_root_is_a_bootstrap_candidate()
    {
        let candidate = detect_install_candidate("vorbisFile.dll", SAMPLE_FILE_BYTES, None)
            .expect("a known loader DLL is detected");
        assert_eq!(candidate.source_root, "vorbisFile.dll");
        assert_eq!(candidate.target_strategy, "game root");

        // The ModLoader ASI is the loader itself: an ASI loader must find it at
        // the game root before `modloader/` can do anything.
        let loader_asi = detect_install_candidate("modloader.asi", SAMPLE_FILE_BYTES, None)
            .expect("the ModLoader ASI is the loader");
        assert_eq!(loader_asi.source_root, "modloader.asi");
        assert_eq!(loader_asi.target_strategy, "game root");

        // A DLL inside a subfolder is not the root loader and must not be
        // promoted to a game-root bootstrap step.
        let nested = detect_install_candidate("wrapper/vorbisFile.dll", SAMPLE_FILE_BYTES, None);
        assert!(
            nested
                .map(|candidate| candidate.target_strategy != "game root")
                .unwrap_or(true),
            "a nested DLL must not claim the game root"
        );
    }

    fn component_paths(path: &str) -> BTreeSet<Component>
    {
        return detect_install_candidate(path, SAMPLE_FILE_BYTES, None)
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("no candidate detected for {path}"))
            .component_paths;
    }
}

    #[test]
    fn gta_iv_top_level_data_is_not_a_game_tree()
    {
        // SA treats a top-level data/ folder as game content; GTA IV's game
        // trees start with common/pc/update, so Data/ there is tool data.
        assert!(
            detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, Some(GameAdapterId::GtaIv))
                .is_none(),
            "a top-level Data folder is not a GTA IV game tree"
        );
        assert!(
            detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, None).is_some(),
            "SA keeps the historical top-level data/ rule"
        );
        let nested = detect_install_candidate(
            "update/common/data/hud.dat",
            1,
            Some(GameAdapterId::GtaIv),
        )
        .expect("a nested game tree still routes");
        assert_eq!(nested.source_root, "update/common");
    }

    #[test]
    fn gta_iv_update_overlay_files_are_copies_not_openiv_steps()
    {
        // Fusion Fix ships its own archives under update/ and its overloader
        // loads them as they are, so they are copies into that tree.
        let iv = Some(GameAdapterId::GtaIv);
        let archive = detect_install_candidate(
            "update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img",
            1,
            iv,
        )
        .expect("an archive under update/ is a copy");
        assert_eq!(archive.source_root, "update/GTAIV.EFLC.FusionFix/IV");
        let wrapped = detect_install_candidate("Pack/update/pc/textures/skydome.wtd", 1, iv)
            .expect("a wrapped update/ tree is found at any depth");
        assert_eq!(wrapped.source_root, "Pack/update/pc/textures");
        let direct = detect_install_candidate("update/Console.img", 1, iv)
            .expect("a file directly in update/ is a copy");
        assert_eq!(
            direct.source_root, "update/Console.img",
            "a file directly in update/ is its own source, never the whole overlay"
        );
        assert!(
            detect_install_candidate("update/Fixes/Install.oiv", 1, iv).is_none(),
            "an OpenIV package is still a tool step"
        );
        assert!(
            detect_install_candidate("radar.img", 1, iv).is_none(),
            "an archive outside update/ is still an OpenIV step"
        );
        assert!(
            detect_install_candidate("update/x.img", 1, Some(GameAdapterId::GtaV)).is_none(),
            "GTA V's update/ loads no loose files"
        );
    }

    #[test]
    fn loose_override_detection_is_adapter_scoped()
    {
        // Legacy Saints Row 3 loads these loose; SR2 uses Mods/ and Remastered
        // has no evidence, so the seam stays empty for them.
        assert!(
            detect_install_candidate("Mod/items.xtbl", 1, Some(GameAdapterId::SaintsRow3))
                .is_some()
        );
        assert!(
            detect_install_candidate("Mod/items.xtbl", 1, Some(GameAdapterId::SaintsRow2))
                .is_none()
        );
        assert!(
            detect_install_candidate(
                "Mod/items.xtbl",
                1,
                Some(GameAdapterId::SaintsRow3Remastered)
            )
            .is_none()
        );
        assert!(detect_install_candidate("Mod/items.xtbl", 1, None).is_none());
    }


    #[test]
    fn a_bare_old_folder_is_an_optional_choice_not_default_content()
    {
        assert_eq!(
            detect_option_group("(old)"),
            Some("(old)".to_string()),
            "an old-version folder is a choice"
        );
        assert_eq!(detect_option_group("Old"), Some("Old".to_string()));
        assert_eq!(
            detect_option_group("Old Versions"),
            None,
            "a versioned reference tree stays documentation, not an option"
        );
        assert_eq!(detect_option_group("Old Town Textures"), None);
    }

    #[test]
    fn an_extract_here_wrapper_is_the_payload_not_an_extra()
    {
        // "Extract to GTA SA folder" contains "extra". Read as an extras
        // option, it enclosed every candidate, so the whole mod was skipped
        // as an unselected option and imported with no install roots.
        assert_eq!(detect_option_group("Extract to GTA SA folder/CLEO/foo.cs"), None);
        assert_eq!(detect_option_group("Extracted/modloader/pack/a.dff"), None);
        assert_eq!(
            detect_option_group("Extras/CLEO/foo.cs"),
            Some("Extras".to_string()),
            "an extras folder is still a choice"
        );
        assert_eq!(
            detect_option_group("ExtraFiles/a.dff"),
            Some("ExtraFiles".to_string())
        );
    }

    #[test]
    fn a_translation_container_is_an_optional_choice()
    {
        assert_eq!(
            detect_option_group("(translation)"),
            Some("(translation)".to_string()),
            "language content is a choice, not default content"
        );
        assert_eq!(
            detect_option_group("Tradução"),
            Some("Tradução".to_string())
        );
        assert_eq!(
            detect_option_group("Translation Setup Guide.txt"),
            None,
            "a longer name is ordinary content"
        );
    }

    #[test]
    fn a_parenthesized_quality_variant_is_a_selectable_option()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-paren-variant-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        std::fs::create_dir_all(source.join("Main")).expect("create fixture");
        std::fs::create_dir_all(source.join("(low textures)")).expect("create fixture");
        std::fs::write(source.join("Main").join("x.txd"), b"high").expect("write fixture");
        std::fs::write(source.join("(low textures)").join("x.txd"), b"low")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option == "(low textures)"),
            "a parenthesized quality variant is a choice: {:?}",
            report.option_groups
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("low textures")),
            "the variant does not overwrite the chosen quality by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cumulative_install_line_keeps_a_named_data_folder_beside_the_file()
    {
        // Menyoo's readme names a file and a data folder in one cumulative
        // sentence. Both belong in the game folder; the folder keeps its name,
        // and neither name is quoted, so source inference alone drops one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cumulative-sources-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("MenyooSP");
        std::fs::create_dir_all(source.join("menyooStuff")).expect("create fixture");
        std::fs::write(source.join("Menyoo.asi"), b"asi").expect("write fixture");
        std::fs::write(source.join("menyooStuff").join("data.xml"), b"<xml/>")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "How to install:\nPlace Menyoo.asi and menyooStuff (and any other important-looking files) in the GTA V directory.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let targets: Vec<(&str, &std::path::Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert!(
            targets.contains(&("Menyoo.asi", game.as_path())),
            "the ASI goes to the game root: {targets:?}"
        );
        assert!(
            targets.contains(&("menyooStuff", game.join("menyooStuff").as_path())),
            "the data folder keeps its name under the game root: {targets:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_new_folder_called_name_is_part_of_the_destination()
    {
        // "create a new folder called \"enzo02\"" names the folder the payload
        // belongs in; copying the folder's contents straight into dlcpacks
        // would put dlc.rpf where the game never looks for it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-called-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("Enzo");
        std::fs::create_dir_all(source.join("enzo02")).expect("create fixture");
        std::fs::write(source.join("enzo02").join("dlc.rpf"), b"dlc").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Installation:
1.- Go to \"/update/x64/dlcpacks/\", create a new folder called \"enzo02\" and put inside the \"dlc.rpf\" file.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("go to"))
            .expect("the copy step is parsed");
        assert_eq!(copy.source.as_deref(), Some("enzo02"));
        assert_eq!(copy.target.as_deref(), Some("update/x64/dlcpacks/enzo02"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "enzo02"
                && operation.target_root == game.join("update/x64/dlcpacks/enzo02")),
            "the payload keeps its named folder: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_arrow_separated_game_path_keeps_the_named_folder()
    {
        // Readmes write game paths with ">" and put the word "folder" before
        // the quoted name. Both must read as one literal destination, and a
        // later path that goes inside update.rpf stays an archive step.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-arrow-path-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("mvisiongt");
        std::fs::create_dir_all(source.join("mvisiongt").join("Add-On")).expect("create fixture");
        std::fs::write(
            source.join("mvisiongt").join("Add-On").join("dlc.rpf"),
            b"dlc",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("mvisiongt").join("Installation.txt"),
            "Installation:

STEP 1

ADD a new folder \"mvisiongt\" to GTA V > mods > update > x64 > dlcpacks and drop the dlc.rpf located in
the download into the folder.

STEP 2

ADD  -    <item>dlcpacks:\\mvisiongt\\</item>
to the end of the dlc list located GTA V > mods > update > update.rpf > common > data

Copy the new dlclist.xml to GTA V > mods > update > update.rpf > common > data
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("add a new folder"))
            .expect("the step is parsed");
        assert_eq!(copy.source.as_deref(), Some("mvisiongt"));
        assert_eq!(
            copy.target.as_deref(),
            Some("mods/update/x64/dlcpacks/mvisiongt")
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "mvisiongt"
                && operation.target_root == game.join("mods/update/x64/dlcpacks/mvisiongt")),
            "the DLC folder lands inside the mods tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        let dlc_list = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("dlclist"))
            .expect("the dlc-list copy step is recorded");
        assert!(
            dlc_list.source.is_none() && dlc_list.target.is_none(),
            "a destination inside update.rpf is never a loose copy: {}",
            dlc_list.source.as_deref().unwrap_or("none")
        );
        assert!(
            dlc_list
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("mods/update/update.rpf")),
            "the review names the archive: {:?}",
            dlc_list.confidence_reasons
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn deletion_guidance_does_not_become_a_copy_destination()
    {
        // "delete all original folders in "Myths Maker/CLEO/Myths" and install
        // only these" is guidance about an installed tree; the same sentence
        // must not replace the ModLoader install with a CLEO copy.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-deletion-guidance-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("mythspack");
        std::fs::create_dir_all(source.join("Myths Maker").join("CLEO").join("Animals"))
            .expect("create fixture");
        std::fs::write(
            source.join("Myths Maker").join("CLEO").join("Animals").join("deer.cs"),
            b"script",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"Myths Maker\" to your Modloader folder.
You can delete all original folders in \"Myths Maker/CLEO/Myths\" and install only these.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let guidance = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("delete"))
            .expect("the deletion sentence is recorded");
        assert!(
            guidance.confidence < crate::settings::readme_auto_confidence(),
            "deletion guidance stays out of the auto plan: {}",
            guidance.confidence
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Myths Maker"
                && operation.target_root == loader),
            "the author's ModLoader root stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_named_without_its_space_still_resolves()
    {
        // "Extract the folder "WheelDetach" to your Modloader folder." names a
        // package folder written "Wheel Detach"; the compact forms match.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compact-name-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("wheelpack");
        std::fs::create_dir_all(source.join("Wheel Detach")).expect("create fixture");
        std::fs::write(
            source.join("Wheel Detach").join("WheelDetach.SA.asi"),
            b"asi",
        )
        .expect("write fixture");
        std::fs::write(source.join("Wheel Detach").join("WheelDetach.ini"), b"ini")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"WheelDetach\" to your Modloader folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("wheeldetach"))
            .expect("the folder sentence is parsed");
        assert_eq!(copy.source.as_deref(), Some("Wheel Detach"));
        assert_eq!(copy.target.as_deref(), Some("modloader"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Wheel Detach"
                && operation.target_root == loader),
            "the named folder installs into the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_multiplayer_platform_tree_is_a_choice()
    {
        // A story-mode tree beside a "(For SAMP)" multiplayer tree: the
        // platform folder is a selectable option, not a second install.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-platform-choice-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(source.join("modloader").join("Story")).expect("create fixture");
        std::fs::write(source.join("modloader").join("Story").join("story.dat"), b"story")
            .expect("write fixture");
        std::fs::create_dir_all(source.join("(For SAMP)").join("modloader").join("SAMP"))
            .expect("create fixture");
        std::fs::write(
            source.join("(For SAMP)").join("modloader").join("SAMP").join("samp.dat"),
            b"samp",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.eq_ignore_ascii_case("(For SAMP)")),
            "the SAMP tree is an install-mode choice: {:?}",
            report.option_groups
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("(For SAMP)")),
            "the multiplayer tree is not installed by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.contains("Story")),
            "the story-mode payload installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn a_payload_with_inner_choices_installs_its_other_content()
    {
        // A payload folder that contains option folders must keep installing its
        // non-option content; the options stay selectable and unselected ones
        // are left out (not skipped with the whole payload).
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-inner-choices-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        for (folder, file, body) in a_payload_with_inner_choices_installs_its_other_content_cases()
        {
            let dir = source.join("Pack").join(folder);
            std::fs::create_dir_all(&dir).expect("create fixture");
            std::fs::write(dir.join(file), body).expect("write fixture");
        }
        std::fs::write(source.join("Pack").join("tool.asi"), b"asi").expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("Option 1")),
            "the inner choices are options: {:?}",
            report.option_groups
        );
        let mut options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = default_plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(sources.contains(&"Pack/Base"), "base content installs: {sources:?}");
        assert!(sources.contains(&"Pack/tool.asi"), "the ASI installs: {sources:?}");
        assert!(
            default_plan
                .operations
                .iter()
                .all(|operation| !operation.source_root.contains("Choices")),
            "an unchosen option is not installed: {sources:?}"
        );
        options
            .includes
            .insert("Pack/Choices/Option 2".to_string());
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == "Pack/Choices/Option 2"),
            "the chosen option installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `a_payload_with_inner_choices_installs_its_other_content`, declared apart from the logic that reads them.
    fn a_payload_with_inner_choices_installs_its_other_content_cases() -> Vec<(&'static str, &'static str, &'static str)>
    {
        return vec![ ("Base", "a.dat", "base"), ("Choices/Option 1", "a.txt", "one"), ("Choices/Option 2", "a.txt", "two"),];
    }


    #[test]
    fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice()
    {
        // "Choose the version that is best for you, and place the folder
        // \"Pack\" inside modloader" names a choice inside the folder; the
        // default installs neither version and an include picks one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-nested-choice-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        for version in a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases()
        {
            let folder = source
                .join("Pack")
                .join("Mobile")
                .join(version);
            std::fs::create_dir_all(&folder).expect("create fixture");
            std::fs::write(folder.join("bottle.txd"), version).expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Choose the version that is best for you, and place the folder \"Pack\" inside modloader.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("HD Version")),
            "the nested versions stay options: {:?}",
            report.option_groups
        );
        let mut options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            default_plan.operations.is_empty(),
            "the unchosen payload is not installed: {:?}",
            default_plan
                .operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        options
            .includes
            .insert("Pack/Mobile/HD Version".to_string());
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root
                == "Pack/Mobile/HD Version"
                && operation.target_root == loader),
            "the chosen version installs into the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `a_payload_folder_that_asks_for_a_version_installs_only_the_choice`, declared apart from the logic that reads them.
    fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases() -> Vec<&'static str>
    {
        return vec!["HD Version", "SD Version"];
    }
    #[test]
    fn a_copy_of_a_loader_container_installs_its_named_folder()
    {
        // Readme: copy the contents of "To copy to game folder" into the game
        // folder. The contents are a literal modloader/<name>/ tree; the named
        // folder is the payload, not a second modloader level.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-loader-container-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(
            source
                .join("Pack")
                .join("To copy to game folder")
                .join("modloader")
                .join("Prop Vehicles"),
        )
        .expect("create fixture");
        std::fs::write(
            source
                .join("Pack")
                .join("To copy to game folder")
                .join("modloader")
                .join("Prop Vehicles")
                .join("x.txd"),
            b"tex",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Copy the contents of the folder \"To copy to game folder\" into the game folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            sources.iter().any(|source| source
                .to_ascii_lowercase()
                .ends_with("to copy to game folder/modloader/prop vehicles")),
            "the named loader folder is the source: {sources:?}"
        );
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.target_root == loader),
            "the payload installs into the package loader folder: {sources:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    #[test]
    fn a_whole_package_sentence_never_replaces_specific_roots()
    {
        // "place both DLL files into the game directory" resolves to the whole
        // package; it must not absorb the two per-file roots the layout gives.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-whole-package-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("loader");
        std::fs::create_dir_all(&source).expect("create fixture");
        for name in a_whole_package_sentence_never_replaces_specific_roots_cases()
        {
            std::fs::write(source.join(name), b"dll").expect("write fixture");
        }
        std::fs::write(
            source.join("ReadMe.txt"),
            "INSTALLATION: place both DLL provided files into game directory, overwriting the old files.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            !sources.contains(&"."),
            "the whole package is not an install root here: {sources:?}"
        );
        for name in a_whole_package_sentence_never_replaces_specific_roots_cases_2()
        {
            assert!(
                plan.operations
                    .iter()
                    .any(|operation| operation.source_root == name
                        && operation.target_root == game),
                "{name} keeps its own root: {sources:?}"
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    /// Cases for `a_whole_package_sentence_never_replaces_specific_roots`, declared apart from the logic that reads them.
    fn a_whole_package_sentence_never_replaces_specific_roots_cases() -> Vec<&'static str>
    {
        return vec!["vorbisFile.dll", "vorbisHooked.dll"];
    }

    /// Cases for `a_whole_package_sentence_never_replaces_specific_roots`, declared apart from the logic that reads them.
    fn a_whole_package_sentence_never_replaces_specific_roots_cases_2() -> Vec<&'static str>
    {
        return vec!["vorbisFile.dll", "vorbisHooked.dll"];
    }
    #[test]
    fn a_target_fallback_uses_the_payload_root_not_the_envelope()
    {
        // A readme says "copy everything inside GameFiles" and later has
        // target-only lines ("create the install folder ..."). The fallback
        // source must be the payload's common root, never the envelope that
        // also holds docs and installers.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-payload-root-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("SR2_pc.exe"), b"exe").expect("write fixture");
        let source = root.join("Pack");
        std::fs::create_dir_all(source.join("ModPack").join("GameFiles")).expect("create fixture");
        for name in a_target_fallback_uses_the_payload_root_not_the_envelope_cases()
        {
            std::fs::write(source.join("ModPack").join("GameFiles").join(name), b"dll")
                .expect("write fixture");
        }
        std::fs::write(source.join("ModPack").join("Install.bat"), b"bat").expect("write fixture");
        std::fs::write(
            source.join("ModPack").join("README.txt"),
            "Copy everything inside GameFiles\\ into \\steamapps\\common\\Saints Row 2\\
1. Install Saints Row 2 in Steam
create the install folder, settings, and save folders.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == "ModPack/GameFiles"
                    && operation.target_root == game),
            "the payload root is planned: {sources:?}"
        );
        assert!(
            !sources.contains(&"ModPack"),
            "the envelope is never the install root: {sources:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }



    /// Cases for `a_target_fallback_uses_the_payload_root_not_the_envelope`, declared apart from the logic that reads them.
    fn a_target_fallback_uses_the_payload_root_not_the_envelope_cases() -> Vec<&'static str>
    {
        return vec!["d3d9.dll", "DFEngine.dll"];
    }
    #[test]
    fn a_conditional_copy_line_offers_optional_content()
    {
        // "If you need a trainer then copy NativeTrainer.asi as well" offers an
        // optional file; it is not a missing dependency. Support prose with no
        // copy verb stays out of the optional path.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-conditional-copy-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("ScriptHookV");
        std::fs::create_dir_all(source.join("bin")).expect("create fixture");
        for name in a_conditional_copy_line_offers_optional_content_cases()
        {
            std::fs::write(source.join("bin").join(name), b"file").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
1. Copy ScriptHookV.dll to the game's main folder.
2. If you need a trainer then copy NativeTrainer.asi as well.
3. If you need help, message me on twitter.
4. If you are having this problem, copy PatchFile.dat to the game folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let trainer = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("trainer"))
            .expect("the conditional line is recorded");
        assert_eq!(trainer.action, crate::prelude::ReadmeAction::ConditionalCopy);
        assert!(
            trainer
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("NativeTrainer.asi")),
            "the optional file is the source: {:?}",
            trainer.source
        );
        assert!(
            report.readme_instructions.iter().all(|instruction| {
                !instruction.text.to_ascii_lowercase().contains("need help")
                    || instruction.action == crate::prelude::ReadmeAction::Requires
            }),
            "support prose is not optional install content"
        );
        let symptom = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("having this problem"))
            .expect("the symptom-gated line is recorded");
        assert_eq!(symptom.action, crate::prelude::ReadmeAction::ConditionalCopy);
        assert!(
            symptom
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("PatchFile.dat")),
            "the conditional patch is the optional source: {:?}",
            symptom.source
        );
        assert!(
            report
                .conditional_sources
                .iter()
                .any(|source| source.ends_with("PatchFile.dat")),
            "the conditional source is offered to the profile: {:?}",
            report.conditional_sources
        );
        let default_options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &default_options);
        assert!(
            default_plan
                .operations
                .iter()
                .all(|operation| !operation.source_root.ends_with("PatchFile.dat")),
            "a conditional copy is never installed by default: {:?}",
            default_plan
                .operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let mut included = default_options.clone();
        included
            .includes
            .insert("bin/PatchFile.dat".to_string());
        let opt_in = crate::prelude::build_install_plan(&report, &included);
        let patch = opt_in
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("PatchFile.dat"))
            .expect("including the source installs the conditional copy");
        assert_eq!(patch.target_root, game);
        assert!(patch.optional, "the included conditional root stays optional");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `a_conditional_copy_line_offers_optional_content`, declared apart from the logic that reads them.
    fn a_conditional_copy_line_offers_optional_content_cases() -> Vec<&'static str>
    {
        return vec!["ScriptHookV.dll", "dinput8.dll", "NativeTrainer.asi", "PatchFile.dat"];
    }
    #[test]
    fn a_refined_root_keeps_its_runtime_file_visible_for_bootstrap()
    {
        // The readme names one DLL inside bin/; refining the coarse bin root
        // away must not hide the ASI loader from bootstrap-plan, which only
        // scans install roots.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-runtime-rescue-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("ScriptHookV");
        std::fs::create_dir_all(source.join("bin")).expect("create fixture");
        std::fs::write(source.join("bin").join("ScriptHookV.dll"), b"hook").expect("write fixture");
        std::fs::write(source.join("bin").join("dinput8.dll"), b"loader").expect("write fixture");
        std::fs::write(source.join("bin").join("NativeTrainer.asi"), b"trainer")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
1. Copy ScriptHookV.dll to the game's main folder, i.e. where GTA5.exe is located.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let hook = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("ScriptHookV.dll"))
            .expect("the readme's DLL is planned");
        assert_ne!(hook.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(hook.target_root, game);
        let loader = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("dinput8.dll"))
            .unwrap_or_else(|| {
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                panic!(
                    "the ASI loader stays visible after the coarse root is refined: {:?}",
                    plan.operations
                        .iter()
                        .map(|operation| (&operation.source_root, &operation.target_kind))
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(loader.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(loader.target_root, game);
        assert!(
            plan.operations
                .iter()
                .all(|operation| operation.source_root != "bin"),
            "the coarse root is refined away"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_navigate_to_folder_completes_the_next_drop_line()
    {
        // A step header names the folder once ("Navigate to \common\data");
        // the following line says only "into the folder". The header's folder
        // is the destination, and the files the refined root leaves out of the
        // plan stay visible as manual steps.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Files").join("Weapon Specs")).expect("create fixture");
        std::fs::create_dir_all(source.join("Files").join("Models").join("weapons.img"))
            .expect("create fixture");
        std::fs::write(
            source.join("Files").join("Weapon Specs").join("WeaponInfo.xml"),
            b"<xml/>",
        )
        .expect("write fixture");
        std::fs::write(
            source
                .join("Files")
                .join("Models")
                .join("weapons.img")
                .join("w_pumpshot.wdr"),
            b"model",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Navigate to \\common\\data
Drag & drop contents of the Weapon Specs folder into the folder
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("weapon specs folder"))
            .expect("the drop line is parsed");
        assert_eq!(copy.source.as_deref(), Some("Files/Weapon Specs"));
        assert_eq!(copy.target.as_deref(), Some("common/data"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "Files/Weapon Specs")
            .expect("the readme root is planned");
        assert_eq!(operation.target_root, game.join("common/data"));
        let recovered = crate::prelude::recovered_manual_payloads(
            &report,
            &report.manual_payloads,
            &plan,
        );
        let model = recovered
            .iter()
            .find(|payload| payload.path.ends_with("w_pumpshot.wdr"))
            .expect("the model the refined root left out is not dropped");
        assert_eq!(model.tool, "OpenIV");
        assert!(
            recovered
                .iter()
                .all(|payload| !payload.path.ends_with("WeaponInfo.xml")),
            "the planned file is not also a manual step"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    #[test]
    fn an_opened_archive_is_the_destination_of_the_next_drag_line()
    {
        // The header opens the archive and says where it lives; the drag line
        // says only "into the archive". The files belong to that archive, even
        // when their names carry no extension the extension rules know.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-archive-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Sounds")).expect("create fixture");
        for name in an_opened_archive_is_the_destination_of_the_next_drag_line_cases()
        {
            std::fs::write(source.join("Sounds").join(name), b"audio").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Open resident.rpf located in \\pc\\audio\\Sfx
Enable Edit mode
Drag & drop contents of the Sounds folder into the archive
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        for name in an_opened_archive_is_the_destination_of_the_next_drag_line_cases_2()
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(name))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("{name} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload.reason.contains("pc/audio/Sfx/resident.rpf"),
                "the step header's archive is the destination: {}",
                payload.reason
            );
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("Drag & drop")),
                "the drag line is the evidence: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }




    /// Cases for `an_opened_archive_is_the_destination_of_the_next_drag_line`, declared apart from the logic that reads them.
    fn an_opened_archive_is_the_destination_of_the_next_drag_line_cases() -> Vec<&'static str>
    {
        return vec!["WEAPONS", "EXPLOSIONS"];
    }

    /// Cases for `an_opened_archive_is_the_destination_of_the_next_drag_line`, declared apart from the logic that reads them.
    fn an_opened_archive_is_the_destination_of_the_next_drag_line_cases_2() -> Vec<&'static str>
    {
        return vec!["WEAPONS", "EXPLOSIONS"];
    }


    #[test]
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy()
    {
        // The readme says to move a folder's files into a container archive
        // (`pc/anim/anim.img`). That is an OpenIV insertion, not a copy to a
        // folder named after the archive, and no loose copy may be planned.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-archive-destination-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("Rivers");
        std::fs::create_dir_all(source.join("anims")).expect("create fixture");
        for wad in a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases()
        {
            std::fs::write(source.join("anims").join(wad), b"wad").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Instalation:\nFor GTA 4: Transfer files from anims folder: GTAIV // pc // anim // anim.img\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("transfer files"))
            .expect("the archive line is recorded");
        assert!(
            copy.source.is_none() && copy.target.is_none(),
            "an archive destination is never a loose folder copy: {}",
            copy.source.as_deref().unwrap_or("none")
        );
        assert!(
            copy.confidence_reasons
                .iter()
                .any(|reason| reason.contains("pc/anim/anim.img")),
            "the review names the archive it belongs in: {:?}",
            copy.confidence_reasons
        );
        for wad in a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases_2()
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(wad))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("{wad} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("anim.img")),
                "the evidence line names the destination archive: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }



    /// Cases for `a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy`, declared apart from the logic that reads them.
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases() -> Vec<&'static str>
    {
        return vec!["melee_player_ground.wad", "move_injured_lower.wad"];
    }

    /// Cases for `a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy`, declared apart from the logic that reads them.
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy_cases_2() -> Vec<&'static str>
    {
        return vec!["melee_player_ground.wad", "move_injured_lower.wad"];
    }

    #[test]
    fn a_folder_the_readme_says_to_create_is_part_of_the_destination()
    {
        // "create a folder called mycar in mods/update/x64/dlcpacks and put
        // dlc.rpf there": the created folder was not part of the destination
        // unless it was the package's own folder name, so dlc.rpf was copied
        // straight into dlcpacks/, where the game never loads it and the next
        // add-on of the same shape overwrites it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-created-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("Car");
        std::fs::create_dir_all(&source).expect("create fixture");
        std::fs::write(source.join("dlc.rpf"), b"dlc").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Install: create a folder called mycar in mods/update/x64/dlcpacks and put dlc.rpf there.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let targets: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks/mycar")),
            "dlc.rpf goes into the folder the readme creates: {targets:?}"
        );
        assert!(
            !plan.operations
                .iter()
                .any(|operation| operation.target_root == game.join("mods/update/x64/dlcpacks")),
            "nothing lands loose in dlcpacks/: {targets:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_readme_naming_the_scripts_folder_installs_there()
    {
        // A GTA V .NET script ships as a bare MyScript.dll whose readme says
        // "put MyScript.dll and MyScript.ini in your scripts folder". The
        // scripts folder was no destination the parser knew, so the step had
        // no target and the script installed nothing.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-scripts-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("MyScript");
        std::fs::create_dir_all(&source).expect("create fixture");
        std::fs::write(source.join("MyScript.dll"), b"dll").expect("write fixture");
        std::fs::write(source.join("MyScript.ini"), b"[a]").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Installation: put MyScript.dll and MyScript.ini in your scripts folder.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let files: usize = plan
            .operations
            .iter()
            .filter(|operation| operation.target_root == game.join("scripts"))
            .map(|operation| operation.file_count)
            .sum();
        let targets: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let shipped = ["MyScript.dll", "MyScript.ini"];
        assert_eq!(files, shipped.len(), "both files go to scripts/: {targets:?}");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_named_file_inside_a_mirrored_destination_is_not_nested_twice()
    {
        // "Copy handling.dat to GTAIV/common/data" in a package whose wrapper
        // `Handling/` mirrors common/data: the file's words also spell the
        // wrapper, which became the source, so its whole tree was copied into
        // common/data and handling.dat landed in common/data/common/data,
        // where the game never reads it, with the readme beside it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-mirrored-destination-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("package");
        let wrapper = package.join("Handling");
        std::fs::create_dir_all(wrapper.join("common").join("data")).expect("create fixture");
        std::fs::write(wrapper.join("common").join("data").join("handling.dat"), b"h").expect("write fixture");
        std::fs::write(wrapper.join("readme.txt"), "Copy handling.dat to GTAIV/common/data and replace.\n")
            .expect("write fixture");
        let report = crate::prelude::analyze_package(&package, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let placements: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let file = "Handling/common/data/handling.dat";
        let landed: Vec<std::path::PathBuf> = plan
            .operations
            .iter()
            .filter_map(|operation| {
                if operation.source_root.eq_ignore_ascii_case(file)
                {
                    return Some(operation.target_root.join("handling.dat"));
                }
                let prefix = format!("{}/", operation.source_root.to_ascii_lowercase());
                let relative = file.to_ascii_lowercase().strip_prefix(&prefix)?.to_string();
                return Some(operation.target_root.join(relative));
            })
            .collect();
        let expected = game.join("common").join("data").join("handling.dat");
        assert_eq!(landed, vec![expected], "handling.dat lands in common/data once: {placements:?}");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
#[cfg(test)]
mod detect_conditional_tests;
