//! Tests that game-tree, overlay and loose-override detection follows the game adapter.

use super::*;

#[test]
fn gta_iv_top_level_data_is_not_a_game_tree()
{
    // SA treats a top-level data/ folder as game content; GTA IV's game
    // trees start with common/pc/update, so Data/ there is tool data.
    assert!(
        detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, Some("gta-iv"))
            .is_none(),
        "a top-level Data folder is not a GTA IV game tree"
    );
    assert!(
        detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, Some("gta-sa")).is_some(),
        "the GTA SA package declares top-level data/ as a game directory"
    );
    assert!(
        detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, None).is_none(),
        "without a loaded package no compiled game-directory vocabulary remains"
    );
    let nested = detect_install_candidate(
        "update/common/data/hud.dat",
        1,
        Some("gta-iv"),
    )
    .expect("a nested game tree still routes");
    assert_eq!(nested.source_root, "update/common");
}

#[test]
fn gta_iv_update_overlay_files_are_copies_not_openiv_steps()
{
    // Fusion Fix ships its own archives under update/ and its overloader
    // loads them as they are, so they are copies into that tree.
    let iv = Some("gta-iv");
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
        detect_install_candidate("update/x.img", 1, Some("gta-v")).is_none(),
        "GTA V's update/ loads no loose files"
    );
}

#[test]
fn loose_override_detection_is_adapter_scoped()
{
    // Legacy Saints Row 3 loads these loose; SR2 uses Mods/ and Remastered
    // has no evidence, so the seam stays empty for them.
    assert!(
        detect_install_candidate("Mod/items.xtbl", 1, Some("saints-row-3"))
            .is_some()
    );
    assert!(
        detect_install_candidate("Mod/items.xtbl", 1, Some("saints-row-2"))
            .is_none()
    );
    assert!(
        detect_install_candidate(
            "Mod/items.xtbl",
            1,
            Some("saints-row-3-remastered")
        )
        .is_none()
    );
    assert!(detect_install_candidate("Mod/items.xtbl", 1, None).is_none());
}

#[test]
fn loose_loader_data_files_follow_resolved_modloader_runtime()
{
    let candidate = detect_install_candidate_with_context("handling.cfg", 1, None, true, &[])
        .expect("a game with ModLoader runtime metadata reads handling.cfg by name");
    assert_eq!(candidate.target_strategy, TargetStrategy::ModLoader.label());
    assert!(
        detect_install_candidate_with_context("handling.cfg", 1, None, false, &[]).is_none(),
        "a game without ModLoader runtime does not treat it as loader data"
    );
    assert!(detect_install_candidate("handling.cfg", 1, None).is_none());
    assert!(detect_install_candidate("handling.cfg", 1, Some("gta-sa")).is_some());
}
