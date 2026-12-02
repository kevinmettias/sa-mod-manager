//! Adapter strategies: per-game behaviour behind `GameAdapterId` so policy
//! code asks the adapter instead of matching game ids. Placement, overlay
//! recognition, detection vocabulary, save locations/scans/snapshots,
//! adoption, bootstrap checks, runtime logs, content hazards and GTA V DLC
//! guidance live here.

use crate::game::GameAdapterId;
use crate::prelude::{TargetKind, normalize_path};
use std::path::{Path, PathBuf};

/// Placement strategy: where a target kind materializes for one adapter.
/// GTA IV and GTA V route into their own loader layouts, Saints Row installs
/// loose content at the game root, and anything unrecognised keeps the
/// historical GTA SA placement so existing behaviour is unchanged.
/// Presentation and scaffold strategies: the placement guidance the game panel
/// shows, and whether OpenIV `.oiv` scaffolding applies (RPF/IMG edits are
/// manual there).
impl GameAdapterId
{
    /// What the manager does with content for this adapter. The strings mirror
    /// `docs/gta-semantics.md`; the strategies themselves are the methods on
    /// this type.
    pub(crate) fn placement_rules(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &[
                "Mod Loader content goes to modloader/<priority>_<mod>.",
                "CLEO scripts and their text/modules live under CLEO/.",
                "Root ASI and proxy DLLs are bootstrap actions and are never auto-applied.",
                "gta3.img edits are written through Mod Loader mirrors.",
            ],
            GameAdapterId::GtaIv => &[
                "ASI/plugins go to plugins/; scripts go to scripts/.",
                "Packages carrying update/, common/, pc/, platform/, TLAD/, TBoGT/, EFLC/ keep that tree.",
                "Proxy DLLs (dinput8, d3d9/vulkan) stay at the game root.",
                "RPF/IMG packages are gated for review; edit them with OpenIV, then import loose results.",
            ],
            GameAdapterId::GtaV => &[
                "ASI plugins and ScriptHookV loaders stay at the game root (ScriptHookV loads .asi there).",
                "ScriptHookVDotNet scripts (.net.dll) go to scripts/.",
                "Packages carrying update/, common/, platform/, x64/, mods/, lml/ keep that tree.",
                "RPF/DLC edits (update.rpf, dlcpacks) are gated for review; build a .oiv scaffold and apply it in OpenIV.",
            ],
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[
                "Loose files are copied to the game root with a journal and backup.",
                "Packages carrying Mods/, packfiles/ or cache/ keep that tree (SR2 Juiced mods, SR3 archives, Remastered cache archives).",
                "VPP/xdelta/Juiced archive edits are not automated; a .vpp_pc replacement is gated for review and copied wholesale only after approval.",
            ],
        };
    }

    /// OpenIV `.oiv` scaffolding applies where RPF/IMG edits stay manual.
    pub(crate) fn uses_openiv_scaffold(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}

/// Package-content strategies: which path prefixes a game treats as a
/// loadable tree, which delivery shapes its runtime understands, and whether
/// the GTA SA runtime mechanics (ModLoader, CLEO, catalog) apply at all.
impl GameAdapterId
{
    /// GTA IV/V load .NET scripts from `scripts/`; SA keeps them beside the
    /// executable and Saints Row keeps mods under `Mods/`.
    pub(crate) fn has_scripts_folder(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }

    /// Saints Row loads each `Mods/<folder>` as one mod (SR2 through Juiced).
    pub(crate) fn mods_folder_is_mod_root(self) -> bool
    {
        return matches!(
            self,
            GameAdapterId::SaintsRow2
                | GameAdapterId::SaintsRow3
                | GameAdapterId::SaintsRow3Remastered
        );
    }

    /// GTA V vehicles can ship as add-on DLC packs; replacement-only packages
    /// get the conversion hint.
    pub(crate) fn supports_add_on_delivery(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaV);
    }

    /// ModLoader profiles, per-folder priorities, CLEO/ASI root layout and the
    /// compatibility catalog are GTA SA runtime mechanics; other adapters used
    /// their own loaders.
    pub(crate) fn has_sa_runtime_mechanics(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaSa);
    }

    /// Phrases with which a package's own readme rules out this adapter's
    /// loader layout. GTA SA readmes sometimes say "not compatible with
    /// ModLoader installation": the mirror heuristic must then route the
    /// payload into the game tree instead of inventing a loader root the author
    /// rejects. GTA IV/V and Saints Row ship no bundled loader to opt out of.
    pub(crate) fn placement_veto_phrases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &[
                "not compatible with modloader",
                "not compatible with mod loader",
                "not compatible with mod-loader",
                "do not use modloader",
                "don't use modloader",
                "without modloader",
            ],
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }
}

impl GameAdapterId
{
    pub(crate) fn target_root(
        self,
        kind: &TargetKind,
        game_root: &Path,
        package_id: &str,
    ) -> PathBuf
    {
        return match self
        {
            GameAdapterId::GtaIv => gta_iv_target_root(kind, game_root),
            GameAdapterId::GtaV => gta_v_target_root(kind, game_root),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                game_root.to_path_buf()
            }
            GameAdapterId::GtaSa => gta_sa_target_root(kind, game_root, package_id),
        };
    }
}

fn gta_sa_target_root(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader => game_root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(package_id)),
        TargetKind::Cleo => game_root.join("CLEO"),
        TargetKind::CleoText => game_root.join("CLEO").join("cleo_text"),
        TargetKind::CleoPlugin => game_root.join("CLEO").join("cleo_plugins"),
        TargetKind::CleoModules => game_root.join("CLEO").join("cleo_modules"),
        TargetKind::CleoSaves => game_root.join("CLEO").join("cleo_saves"),
        TargetKind::Asi => game_root.to_path_buf(),
        // SA has no script folder; a `.net.dll` script is not an SA artifact, so
        // keep it beside the executable rather than inventing a loader layout.
        TargetKind::Scripts => game_root.to_path_buf(),
        TargetKind::Bootstrap => game_root.to_path_buf(),
        TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// GTA IV placement: ASI/plug-ins live in `plugins/`, script mods in
/// `scripts/`, and proxy DLLs stay at the game root. There is no Mod Loader
/// equivalent.
fn gta_iv_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::ModLoader | TargetKind::Asi | TargetKind::CleoPlugin | TargetKind::CleoModules =>
        {
            game_root.join("plugins")
        }
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves => game_root.join("scripts"),
        TargetKind::Scripts => game_root.join("scripts"),
        TargetKind::Bootstrap | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// GTA V placement: ASI/plugins load from the game root (ScriptHookV), .NET
/// scripts load from `scripts/`, and packages that already carry a game tree
/// keep it.
fn gta_v_target_root(kind: &TargetKind, game_root: &Path) -> PathBuf
{
    return match kind
    {
        TargetKind::Cleo | TargetKind::CleoText | TargetKind::CleoSaves | TargetKind::Scripts =>
        {
            game_root.join("scripts")
        }
        TargetKind::ModLoader
        | TargetKind::CleoPlugin
        | TargetKind::CleoModules
        | TargetKind::Asi
        | TargetKind::Bootstrap
        | TargetKind::DirectManaged => game_root.to_path_buf(),
    };
}

/// Overlay strategy: whether a package source already carries a tree this
/// game's install uses (`common/...`, `update/...`, `Mods/<mod>`, ...) and
/// where that tree lands. `None` means the source is ordinary payload.
impl GameAdapterId
{
    pub(crate) fn overlay_target(self, game_root: &Path, source: &str) -> Option<PathBuf>
    {
        return match self
        {
            GameAdapterId::GtaIv => gta_iv_overlay_target(game_root, source),
            GameAdapterId::GtaV => gta_v_overlay_target(game_root, source),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                saints_row_overlay_target(game_root, source)
            }
            GameAdapterId::GtaSa => None,
        };
    }
}

/// A Saints Row package that carries a `Mods/`, `packfiles/` or (Remastered)
/// `cache/` tree keeps that tree; `Mods/<mod>` is how SR2's Juiced patch
/// discovers its mods, and Remastered keeps its `.vpp_pc` archives in `cache/`.
fn saints_row_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    let normalized = normalize_path(source);
    let first = normalized.split('/').next()?.to_ascii_lowercase();
    if first != "mods" && first != "packfiles" && first != "cache"
    {
        return None;
    }
    return Some(game_root.join(&normalized));
}

/// A package that already carries a GTA V tree (`update/`, `common/`, `mods/`,
/// `lml/`, ...) keeps the whole overlay-relative prefix, whether the tree sits
/// at the archive root or under an author/locale wrapper folder.
fn gta_v_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    const OVERLAY_FOLDERS: [&str; 9] = [
        "update", "common", "platform", "mods", "lml", "scripts", "plugins", "x64", "battleye",
    ];
    const ROOT_ALIASES: [&str; 3] = ["gtav", "gta v", "grand theft auto v"];
    return nested_overlay_target(game_root, source, &ROOT_ALIASES, &OVERLAY_FOLDERS);
}

/// A package that already carries a GTA IV game-folder tree (`update/`,
/// `common/`, `plugins/`, ...) keeps that tree: its contents are copied into the
/// matching folder rather than flattened into the game root.
///
/// `GTAIV`, `IV` and `EFLC` are *container* names for the install itself (or an
/// episode set stored at the install root), so they are stripped: `GTAIV/pc`
/// means `pc`, and `EFLC/TBoGT/common` means `TBoGT/common`. Wrapper prefixes
/// before either kind of folder (`Some Mod/Main Files/common`) do not matter;
/// the tree is found at any depth.
fn gta_iv_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    const OVERLAY_FOLDERS: [&str; 8] = [
        "update", "common", "pc", "plugins", "scripts", "platform", "TLAD", "TBoGT",
    ];
    const ROOT_ALIASES: [&str; 3] = ["gtaiv", "iv", "eflc"];
    return nested_overlay_target(game_root, source, &ROOT_ALIASES, &OVERLAY_FOLDERS);
}

/// Find the first path segment that names an overlay folder or a root alias.
/// An overlay folder keeps everything from that segment onward; a root alias is
/// dropped, leaving the install-relative suffix. Wrapper segments before the
/// match are ignored, so `Author/Main Files/common` is the `common` tree.
fn nested_overlay_target(
    game_root: &Path,
    source: &str,
    root_aliases: &[&str],
    overlay_folders: &[&str],
) -> Option<PathBuf>
{
    let normalized = normalize_path(source);
    let parts: Vec<&str> = normalized
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for (index, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        if root_aliases
            .iter()
            .any(|alias| alias.eq_ignore_ascii_case(&lower))
        {
            let suffix = parts[index + 1..].join("/");
            if suffix.is_empty()
            {
                return Some(game_root.to_path_buf());
            }
            return Some(game_root.join(suffix));
        }
        if overlay_folders
            .iter()
            .any(|folder| folder.eq_ignore_ascii_case(&lower))
        {
            return Some(game_root.join(parts[index..].join("/")));
        }
    }
    return None;
}

/// Where a game keeps its saves, as data the save module turns into
/// filesystem candidates: Documents-relative folders in preference order, an
/// optional Steam cloud app id, and an optional LOCALAPPDATA-relative folder
/// that outranks Documents (SR2 keeps saves beside its local game data).
pub(crate) struct SaveLocations
{
    pub(crate) documents_folders: &'static [&'static [&'static str]],
    pub(crate) steam_app_id: Option<&'static str>,
    pub(crate) local_app_data_folder: Option<&'static [&'static str]>,
}

/// How a save folder is scanned for this adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveScanKind
{
    /// Rockstar save files with this prefix (`sgta4`, `sgta5`).
    Star(&'static str),
    SaintsRow2,
    SaintsRow3,
    Generic,
}

/// Which files a save snapshot keeps for this adapter: the saves themselves
/// plus the profile/settings files written beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveSnapshotKind
{
    /// `.bbsave` saves with `profile.dat`/`settings.dat`.
    SaintsRow2,
    /// `.sr3s_pc`/`.sr3s` saves.
    SaintsRow3,
    /// Rockstar `Profiles/<id>` trees with `controlmap.dat`.
    RockstarProfile,
    /// Everything the generic snapshot rule keeps.
    Generic,
}

impl GameAdapterId
{
    pub(crate) fn save_locations(self) -> SaveLocations
    {
        return match self
        {
            GameAdapterId::GtaIv => SaveLocations {
                documents_folders: &[
                    &["Rockstar Games", "GTA IV"],
                    // Episodes from Liberty City keeps its own profile folder.
                    &["Rockstar Games", "EFLC"],
                ],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            GameAdapterId::GtaV => SaveLocations {
                documents_folders: &[&["Rockstar Games", "GTA V"]],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            GameAdapterId::SaintsRow2 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row 2"]],
                steam_app_id: None,
                // SR2 keeps saves and settings beside its local game data.
                local_app_data_folder: Some(&["THQ", "Saints Row 2"]),
            },
            GameAdapterId::SaintsRow3 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third"]],
                // SR3 stores saves in Steam cloud; keep a Documents fallback.
                steam_app_id: Some("55230"),
                local_app_data_folder: None,
            },
            GameAdapterId::SaintsRow3Remastered => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third Remastered"]],
                steam_app_id: Some("978300"),
                local_app_data_folder: None,
            },
            GameAdapterId::GtaSa => SaveLocations {
                documents_folders: &[
                    &["GTA San Andreas User Files"],
                    &["Rockstar Games", "GTA IV"],
                ],
                steam_app_id: None,
                local_app_data_folder: None,
            },
        };
    }

    pub(crate) fn save_snapshot_kind(self) -> SaveSnapshotKind
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => SaveSnapshotKind::SaintsRow2,
            GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered =>
            {
                SaveSnapshotKind::SaintsRow3
            }
            GameAdapterId::GtaIv | GameAdapterId::GtaV => SaveSnapshotKind::RockstarProfile,
            GameAdapterId::GtaSa => SaveSnapshotKind::Generic,
        };
    }

    pub(crate) fn save_scan_kind(self) -> SaveScanKind
    {
        return match self
        {
            GameAdapterId::GtaIv => SaveScanKind::Star("sgta4"),
            GameAdapterId::GtaV => SaveScanKind::Star("sgta5"),
            GameAdapterId::SaintsRow2 => SaveScanKind::SaintsRow2,
            GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered =>
            {
                SaveScanKind::SaintsRow3
            }
            GameAdapterId::GtaSa => SaveScanKind::Generic,
        };
    }

    /// A standalone Episodes install prefers `Rockstar Games\EFLC` when both
    /// save folders exist.
    pub(crate) fn save_folder_prefers_eflc(self, variant: Option<&str>) -> bool
    {
        let Some(variant) = variant else {
            return false;
        };
        let eflc_variant = variant.eq_ignore_ascii_case("eflc");
        return eflc_variant && self == GameAdapterId::GtaIv;
    }
}

#[cfg(test)]
mod strategy_boundary_tests
{
    /// Policy modules that run for every adapter must ask the strategy instead
    /// of matching game ids. Adapter-scoped modules (the per-game doctor
    /// collectors, UI wording and tests) are exempt because they are already
    /// inside one game's implementation.
    const STRATEGY_CONSUMERS: &[(&str, &str)] = &[
        ("workspace/compat.rs", include_str!("workspace/compat.rs")),
        ("workspace/preflight.rs", include_str!("workspace/preflight.rs")),
        ("workspace/adopt.rs", include_str!("workspace/adopt.rs")),
        ("workspace/bootstrap.rs", include_str!("workspace/bootstrap.rs")),
        ("workspace/load_order.rs", include_str!("workspace/load_order.rs")),
        ("parsing/detect.rs", include_str!("parsing/detect.rs")),
        (
            "planning/run_parts/part_01.rs",
            include_str!("planning/run_parts/part_01.rs"),
        ),
        ("cli_parts/part_04.rs", include_str!("cli_parts/part_04.rs")),
        (
            "ui/views_parts/part_02.rs",
            include_str!("ui/views_parts/part_02.rs"),
        ),
        (
            "ui/views_parts/part_11_health.rs",
            include_str!("ui/views_parts/part_11_health.rs"),
        ),
        (
            "ui/views_parts/part_13_game.rs",
            include_str!("ui/views_parts/part_13_game.rs"),
        ),
        (
            "ui/actions_parts/part_05.rs",
            include_str!("ui/actions_parts/part_05.rs"),
        ),
    ];

    #[test]
    fn policy_modules_ask_the_adapter_instead_of_matching_game_ids()
    {
        for (name, source) in STRATEGY_CONSUMERS
        {
            let offending: Vec<&str> = source
                .lines()
                .filter(|line| line.contains("GameAdapterId::"))
                .collect();
            assert!(
                offending.is_empty(),
                "{name} matches game ids directly; ask the GameAdapterId strategy instead: {offending:?}"
            );
        }
    }
}
