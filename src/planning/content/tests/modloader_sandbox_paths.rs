//! Tests for where a target sits in `ModLoader`'s per-mod sandbox: its mod folder and the virtual asset it resolves to.

use super::super::{modloader_folder_from_target, modloader_virtual_asset};

#[test]
fn virtual_asset_strips_sandbox_and_img_container()
{
    // Streamed model resolves by base name, ignoring the img container.
    assert_eq!(
        modloader_virtual_asset("modloader/ModA/gta3.img/infernus.dff").as_deref(),
        Some("infernus.dff")
    );
    assert_eq!(
        modloader_virtual_asset("modloader/ModB/infernus.dff").as_deref(),
        Some("infernus.dff")
    );
    // Non-streamed data keeps its relative path (minus the sandbox folder).
    assert_eq!(
        modloader_virtual_asset("modloader/ModA/data/handling.cfg").as_deref(),
        Some("data/handling.cfg")
    );
    // A bare sandbox folder with no file is not comparable.
    assert_eq!(modloader_virtual_asset("modloader/ModA").as_deref(), None);
}

#[test]
fn folder_from_target_extracts_named_sandbox()
{
    assert_eq!(
        modloader_folder_from_target("modloader/vehicle/gta3.img").as_deref(),
        Some("vehicle")
    );
    // A target that is itself the sandbox folder yields that folder.
    assert_eq!(
        modloader_folder_from_target("modloader/HD_Roads").as_deref(),
        Some("HD_Roads")
    );
    // Bare `modloader` (no named subfolder) and non-modloader targets yield none.
    assert_eq!(modloader_folder_from_target("modloader").as_deref(), None);
    assert_eq!(modloader_folder_from_target("cleo").as_deref(), None);
}
