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
