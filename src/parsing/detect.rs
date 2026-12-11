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
        .or_else(|| detect_img_candidate(&detection))
        .or_else(|| detect_script_candidate(&detection))?;
    // Recorded here, once, so every detector contributes its file to the
    // candidate without each constructor repeating the plumbing.
    candidate.file_paths.push(path.to_string());
    return Some(candidate);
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
    let path = detection.path;
    let lower = detection.lower;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if lower.ends_with(".cleo") || parts.contains(&"cleo_plugins")
    {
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
    let path = detection.path;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if parts.contains(&"cleo_modules")
    {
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
    let path = detection.path;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if parts.contains(&"cleo_saves")
    {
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
    let path = detection.path;
    let lower = detection.lower;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let notes = BTreeSet::new();
    if lower.ends_with(".fxt") || parts.contains(&"cleo_text")
    {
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
    let path = detection.path;
    let lower = detection.lower;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let notes = BTreeSet::new();
    if parts[0] == "cleo" || has_cleo_script_extension(lower)
    {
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
    let path = detection.path;
    let lower = detection.lower;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if lower.ends_with(".asi")
    {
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

fn detect_plugin_config_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>{
    let path = detection.path;
    let lower = detection.lower;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if lower.ends_with(".ini") && is_plugin_config_candidate(lower)
    {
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
    let path = detection.path;
    let parts = detection.parts;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let notes = BTreeSet::new();
    if has_known_game_directory(parts, detection.adapter)
    {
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
    let gta_iv_or_v = adapter
        .map(|adapter| adapter.game_directories_only_below_root())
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
        .map(|adapter| adapter.game_directories_only_below_root())
        .unwrap_or(false);
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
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

fn detect_img_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let path = detection.path;
    let lower = detection.lower;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if lower.contains("gta3.img/") || lower.ends_with(".dff") || lower.ends_with(".txd")
    {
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

fn detect_script_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let path = detection.path;
    let lower = detection.lower;
    let size = detection.size;
    let mut component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    if lower.ends_with(".scm") || lower.ends_with("script.img")
    {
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

/// Whether a lowercased folder name speaks of extras (`Extras`, `ExtraFiles`,
/// `[Extra]`). "Extract to GTA SA folder" is the payload's wrapper, not an
/// extra, though it contains the word.
fn names_extras(lower: &str) -> bool
{
    return lower
        .match_indices("extra")
        .any(|(index, word)| !lower[index + word.len()..].starts_with("ct"));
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
            || names_extras(&lower)
            || lower == "en"
            || lower == "pt";

        if is_option
        {
            let part_count = parts.len();
            let depth =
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

struct DetectedInstallTarget<'a>
{
    source_root: &'a str,
    target: &'a str,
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

#[cfg(test)]
include!("detect_tests_01.rs");
#[cfg(test)]
#[path = "detect_conditional_tests.rs"]
mod detect_conditional_tests;
