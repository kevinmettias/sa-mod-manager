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
    pub(crate) fn has_openiv_scaffold_use(self) -> bool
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
    pub(crate) fn is_mods_folder_mod_root(self) -> bool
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
    pub(crate) fn has_add_on_delivery_support(self) -> bool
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

    /// Whether the game's executable is 64-bit. A plugin shipped as `x86` and
    /// `x64` builds runs only in the build matching it.
    pub(crate) fn is_64_bit_game(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaV | GameAdapterId::SaintsRow3Remastered);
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
            GameAdapterId::GtaSa => &SA_MODLOADER_VETO_PHRASES,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// Phrases naming an install without this adapter's loader. Alone they rule
    /// the loader layout out like [`Self::placement_veto_phrases`]; beside
    /// another mention of the loader (copy the `With ModLoader` folder into
    /// modloader, or use the files in `Without ModLoader`) they name an
    /// alternative method, and the loader layout stands.
    pub(crate) fn loader_free_phrases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_MODLOADER_FREE_PHRASES,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }

    /// How a readme names this adapter's loader, lowercased.
    pub(crate) fn loader_readme_names(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_MODLOADER_NAMES,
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
        // SA's ASI loaders read plugins from `scripts/` as well as beside the
        // executable; a readme that names the scripts folder means that one.
        TargetKind::Scripts => game_root.join("scripts"),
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
/// The tree may sit under a release wrapper folder, as GTA IV and V trees do.
fn saints_row_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(game_root, source, &[], &SAINTS_ROW_OVERLAY_FOLDERS);
}

/// A package that already carries a GTA V tree (`update/`, `common/`, `mods/`,
/// `lml/`, ...) keeps the whole overlay-relative prefix, whether the tree sits
/// at the archive root or under an author/locale wrapper folder.
const GTA_V_OVERLAY_FOLDERS: [&str; 9] =
    ["update", "common", "platform", "mods", "lml", "scripts", "plugins", "x64", "battleye"];
const GTA_V_ROOT_ALIASES: [&str; 4] = ["gtav", "gta v", "gta 5", "grand theft auto v"];

fn gta_v_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(
        game_root,
        source,
        &GTA_V_ROOT_ALIASES,
        &GTA_V_OVERLAY_FOLDERS,
    );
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
const GTA_IV_OVERLAY_FOLDERS: [&str; 8] = [
    "update", "common", "pc", "plugins", "scripts", "platform", "TLAD", "TBoGT",
];
const GTA_IV_ROOT_ALIASES: [&str; 4] = ["gtaiv", "iv", "eflc", "gta 4"];

fn gta_iv_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(
        game_root,
        source,
        &GTA_IV_ROOT_ALIASES,
        &GTA_IV_OVERLAY_FOLDERS,
    );
}

fn absolute_path_target(
    game_root: &Path,
    line: &str,
    root_aliases: &[&str],
    overlay_folders: &[&str],
) -> Option<PathBuf>
{
    let slashed = line.replace(['\\', '>'], "/");
    let lower = slashed.to_ascii_lowercase();
    let has_backslash = line.contains('\\');
    let mut candidates: Vec<(usize, bool)> = Vec::new();
    for alias in root_aliases
    {
        if let Some(index) = word_boundary_index(&lower, alias)
        {
            candidates.push((index, true));
        }
    }
    for folder in overlay_folders
    {
        if let Some(index) = word_boundary_index(&lower, folder)
        {
            candidates.push((index, false));
        }
    }
    candidates.sort_by_key(|(index, _)| *index);
    // A game-name alias is the anchor of an absolute path; an overlay word
    // before it is part of the sentence ("Copy update folder to X:\Grand Theft
    // Auto V\") and names the thing being copied, not a destination segment.
    let alias_anchor = candidates
        .iter()
        .find(|(_, is_alias)| *is_alias)
        .map(|(index, _)| *index);
    let candidates = match alias_anchor
    {
        Some(index) => vec![(index, true)],
        None => candidates,
    };
    for (index, is_alias) in candidates
    {
        let tail = trim_path_tail(&slashed[index..]);
        if !has_backslash && !tail.contains('/')
        {
            continue;
        }
        let relative = if is_alias
        {
            tail.split_once('/')
                .map(|(_, rest)| rest.trim_start_matches('/').to_string())
                .unwrap_or_default()
        }
        else
        {
            tail.to_string()
        };
        let relative = tighten_path_segments(&relative);
        if relative.is_empty()
        {
            // A path that names only the game root ("X:\Grand Theft Auto V\")
            // is the root itself, not an unresolved destination. Require a
            // path-like prefix so a prose mention of the game name is not
            // turned into a destination.
            if is_alias && is_path_context_before_alias(&slashed[..index])
            {
                return Some(game_root.join("."));
            }
            continue;
        }
        return Some(game_root.join(relative));
    }
    return None;
}

/// Where a game keeps its saves, as data the save module turns into
/// filesystem candidates: Documents-relative folders in preference order, an
/// optional Steam cloud app id, and an optional LOCALAPPDATA-relative folder
/// that outranks Documents (SR2 keeps saves beside its local game data).
const SA_OVERLAY_FOLDERS: [&str; 7] =
    ["modloader", "cleo", "data", "models", "text", "anim", "audio"];
const SA_ROOT_ALIASES: [&str; 3] = ["gta san andreas", "gta sa", "san andreas"];
const SAINTS_ROW_OVERLAY_FOLDERS: [&str; 3] = ["mods", "packfiles", "cache"];

impl GameAdapterId
{
    /// The vocabulary readmes use for this install's root folder (`GTA 5`,
    /// `GTAV`, `Grand Theft Auto V`), so a prose line that names the game
    /// folder resolves to the root. The mapping belongs to the adapter, not to
    /// the generic readme parser.
    pub(crate) fn root_aliases(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_ROOT_ALIASES,
            GameAdapterId::GtaIv => &GTA_IV_ROOT_ALIASES,
            GameAdapterId::GtaV => &GTA_V_ROOT_ALIASES,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                &[]
            }
        };
    }

    /// The game-relative destination a readme line spells out as a path, using
    /// this adapter's overlay folders and install-name aliases. A line such as
    /// `x:\Grand Theft Auto V\update\x64\dlcpacks` yields `update/x64/dlcpacks`;
    /// the drive letter, install-name alias and wrapper prose around it are
    /// ignored. Returns `None` when the line has no path-like token for this
    /// adapter, so ordinary prose ("copy the data folder") cannot invent a
    /// destination.
    pub(crate) fn readme_path_target(self, game_root: &Path, line: &str) -> Option<PathBuf>
    {
        let (root_aliases, overlay_folders) = match self
        {
            GameAdapterId::GtaSa => (&SA_ROOT_ALIASES[..], &SA_OVERLAY_FOLDERS[..]),
            GameAdapterId::GtaIv => (&GTA_IV_ROOT_ALIASES[..], &GTA_IV_OVERLAY_FOLDERS[..]),
            GameAdapterId::GtaV => (&GTA_V_ROOT_ALIASES[..], &GTA_V_OVERLAY_FOLDERS[..]),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                (&[] as &[&str], &SAINTS_ROW_OVERLAY_FOLDERS[..])
            }
        };
        return absolute_path_target(game_root, line, root_aliases, overlay_folders);
    }
}

/// Whether the text before a game-name alias looks like the start of a path
/// rather than prose: an absolute drive path or a folder separator. A sentence
/// such as "This mod is for Grand Theft Auto V" has neither.
fn is_path_context_before_alias(prefix: &str) -> bool
{
    return prefix.is_empty() || prefix.contains(':') || prefix.contains('/');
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
    pub(crate) fn is_save_folder_preferring_eflc(self, variant: Option<&str>) -> bool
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
    ///
    /// Each entry is a module root under `src/`; the scan covers the root file
    /// and every submodule file in the folder of the same name.
    const STRATEGY_CONSUMERS: &[&str] = &[
        "workspace/compat.rs",
        "workspace/preflight.rs",
        "workspace/adopt.rs",
        "workspace/bootstrap.rs",
        "workspace/load_order.rs",
        "parsing/detect.rs",
        "planning/run.rs",
        "cli.rs",
        "ui/views.rs",
        "ui/actions.rs",
    ];

    #[test]
    fn policy_modules_ask_the_adapter_instead_of_matching_game_ids()
    {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for relative in STRATEGY_CONSUMERS
        {
            let source = read_module_tree(&root.join(relative));
            let offending: Vec<&str> = source
                .lines()
                .filter(|line| line.contains("GameAdapterId::"))
                .collect();
            assert!(
                offending.is_empty(),
                "{relative} matches game ids directly; ask the GameAdapterId strategy instead: {offending:?}"
            );
        }
    }

    /// The production source of a module: its root file and every submodule
    /// file beneath the folder of the same name, each read up to its first
    /// `#[cfg(test)]`. Test-only files are skipped. A missing root fails the
    /// test, so a moved module cannot pass by being read as empty.
    fn read_module_tree(root_file: &std::path::Path) -> String
    {
        let root_text = std::fs::read_to_string(root_file)
            .unwrap_or_else(|error| panic!("read policy module {}: {error}", root_file.display()));
        let mut combined = production_source(&root_text);
        let mut pending = vec![root_file.with_extension("")];
        while let Some(directory) = pending.pop()
        {
            let Ok(entries) = std::fs::read_dir(&directory)
            else
            {
                continue;
            };
            let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
            paths.sort();
            for path in paths
            {
                if is_test_only(&path)
                {
                    continue;
                }
                if path.is_dir()
                {
                    pending.push(path);
                    continue;
                }
                if path.extension().is_some_and(|extension| extension == "rs")
                {
                    let text = std::fs::read_to_string(&path)
                        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
                    combined.push_str(&production_source(&text));
                }
            }
        }
        return combined;
    }

    /// A file or folder that holds only tests: `tests`, `tests.rs` or `*_tests.rs`.
    fn is_test_only(path: &std::path::Path) -> bool
    {
        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
        return stem == "tests" || stem.ends_with("_tests");
    }

    /// The lines of one file before its first `#[cfg(test)]`.
    fn production_source(text: &str) -> String
    {
        let mut production = String::new();
        for line in text.lines()
        {
            if line.trim() == "#[cfg(test)]"
            {
                break;
            }
            production.push_str(line);
            production.push('\n');
        }
        return production;
    }
}

impl GameAdapterId
{
    /// Whether this adapter's runtime merges a shared game-resource file by
    /// record instead of letting one copy win. San Andreas is the only in-scope
    /// game with ModLoader's std.data mergers, and they apply only inside the
    /// `modloader/<folder>/` sandbox; a loose-placement adapter copies one
    /// winner per target, so a shared `.ide` or `handling.cfg` there is an
    /// override, not a merge.
    pub(crate) fn has_game_resource_file_merge(self, target: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaSa)
        {
            return false;
        }
        let normalized = normalize_path(target).to_ascii_lowercase();
        let mut segments = normalized.split('/');
        if segments.next() != Some("modloader")
        {
            return false;
        }
        let Some(folder) = segments.next() else
        {
            return false;
        };
        if folder.is_empty() || folder.starts_with('.')
        {
            return false;
        }
        return crate::planning::is_mergeable_game_resource_file(&normalized);
    }

    /// Whether the game's loader reads this file by its name from anywhere in a
    /// mod folder, so a loose copy is mod content even outside `data/`: San
    /// Andreas' ModLoader std.data finds `handling.cfg`, `carcols.dat` and every
    /// `.ide` that way, as std.stream finds a loose `.dff`.
    pub(crate) fn is_loose_loader_data_file(self, path: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaSa)
        {
            return false;
        }
        let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        return crate::planning::is_mergeable_game_resource_file(path)
            || OVERRIDE_ONLY_LOADER_DATA.contains(&name.as_str());
    }
}

/// San Andreas data files `ModLoader` reads by name from a mod folder without
/// merging them: the highest-priority copy wins. A weather mod is often its
/// `timecyc.dat` alone.
const OVERRIDE_ONLY_LOADER_DATA: [&str; 2] = ["timecyc.dat", "popcycle.dat"];

#[cfg(test)]
mod merge_semantics_tests
{
    use super::*;

    #[test]
    fn only_the_modloader_adapter_merges_resource_files_in_its_sandbox()
    {
        assert!(
            GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/handling.cfg")
        );
        assert!(GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/maps/x.ide"));
        assert!(
            !GameAdapterId::GtaSa.has_game_resource_file_merge("data/handling.cfg"),
            "a copy outside the ModLoader sandbox is winner-take-all"
        );
        assert!(
            !GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/timecyc.dat"),
            "override-only data is never merged"
        );
        assert!(
            !GameAdapterId::GtaIv.has_game_resource_file_merge("modloader/ModA/data/handling.cfg"),
            "a folder named modloader does not give another game merge semantics"
        );
        assert!(!GameAdapterId::GtaIv.has_game_resource_file_merge("common/data/vehicles.ide"));
        assert!(
            !GameAdapterId::GtaV
                .has_game_resource_file_merge("update/update.rpf/common/data/vehicles.ide")
        );
        assert!(!GameAdapterId::SaintsRow2.has_game_resource_file_merge("data/handling.cfg"));
    }
}

/// A readme often spaces the separators of a game path ("GTAIV // pc // anim
/// // anim.img"). Each segment is trimmed and empty segments dropped, so the
/// destination is one clean relative path instead of prose with slashes.
pub(crate) fn tighten_path_segments(relative: &str) -> String
{
    return relative
        .split('/')
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
}

/// Index of `word` in `lower` on whole word boundaries, so `iv` does not match
/// inside `driver` and `mods` does not match inside `modsets`.
fn word_boundary_index(lower: &str, word: &str) -> Option<usize>
{
    let mut from = 0;
    while let Some(offset) = lower[from..].find(word)
    {
        let start = from + offset;
        let end = start + word.len();
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .map(|character| !character.is_ascii_alphanumeric())
            .unwrap_or(true);
        let after_ok = lower[end..]
            .chars()
            .next()
            .map(|character| !character.is_ascii_alphanumeric())
            .unwrap_or(true);
        if before_ok && after_ok
        {
            return Some(start);
        }
        from = start + 1;
    }
    return None;
}

/// Strip prose punctuation a readme puts after a path (`…\dlcpacks).`) and
/// anything after a sentence-ending phrase.
pub(crate) fn trim_path_tail(text: &str) -> &str
{
    let mut end = text.len();
    for (index, character) in text.char_indices()
    {
        if matches!(character, ',' | ';' | ')' | ']' | '"' | '\'')
        {
            end = index;
            break;
        }
    }
    let tail = &text[..end];
    let lower = tail.to_ascii_lowercase();
    // Prose after the path ("…\dlcpacks and copy the files") is not part of it.
    // A spaced dash introduces prose too ("…\common\data – and extract").
    let prose = [
        " and ", " then ", " to ", " into ", " from ", " with ", " so ", " for ", " - ",
        " – ", " — ",
    ]
        .iter()
        .filter_map(|phrase| lower.find(phrase))
        .filter(|index| lower[..*index].contains('/'))
        .min()
        .unwrap_or(tail.len());
    let path = tail[..prose]
        .trim()
        .trim_end_matches(['.', ',', ';', ':', ')', ']', '"', '\'']);
    return without_folder_noun(path);
}

/// A readme names a path as a folder ("…\CLEO folder", "…/data/maps folder
/// please"): the noun, and the prose after it, end the last segment. Earlier
/// segments keep their spaces (`Grand Theft Auto V`, `Main Files`).
fn without_folder_noun(path: &str) -> &str
{
    let last_start = path.rfind(['/', '\\']).map_or(0, |separator| separator.saturating_add(1));
    let Some(last) = path.get(last_start..) else {
        return path;
    };
    let lower = last.to_ascii_lowercase();
    let noun_at = FOLDER_NOUNS.iter().filter_map(|noun| spaced_word_index(&lower, noun)).min();
    let Some(offset) = noun_at else {
        return path;
    };
    return path.get(..last_start.saturating_add(offset)).map_or(path, str::trim_end);
}

/// Where ` word` stands in `lower` as a word of its own after a space: the
/// index of that space. `my_folder` and `folders2` hold no such word.
fn spaced_word_index(lower: &str, word: &str) -> Option<usize>
{
    let needle = format!(" {word}");
    return lower.match_indices(&needle).map(|(start, _)| start).find(|start| {
        let end = start.saturating_add(needle.len());
        let next = lower.get(end..).and_then(|rest| rest.chars().next());
        return next.is_none_or(|character| !character.is_ascii_alphanumeric());
    });
}

/// The words a readme puts after a path it names as a folder.
const FOLDER_NOUNS: [&str; 5] = ["folder", "folders", "directory", "directories", "dir"];

#[cfg(test)]
mod readme_path_tests
{
    use super::*;

    #[test]
    fn a_path_followed_by_an_em_dash_and_prose_still_resolves()
    {
        assert_eq!(
            adapter_relative(
                GameAdapterId::GtaV,
                "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data – and extract the \"dlclist.xml\" in some folder of your choice."
            )
            .as_deref(),
            Some("update/update.rpf/common/data"),
            "the dash and trailing prose are not part of the path"
        );
        assert_eq!(
            adapter_relative(
                GameAdapterId::GtaV,
                "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data — and extract the \"dlclist.xml\" in some folder of your choice.\r"
            )
            .as_deref(),
            Some("update/update.rpf/common/data"),
            "an em dash and a carriage return are not path characters"
        );
    }

    #[test]
    fn the_folder_noun_after_a_readme_path_is_not_part_of_it()
    {
        // "Copy to your GTA San Andreas\CLEO folder" planned the copy into a
        // folder named `CLEO folder`: the noun after the path, and any prose
        // after it, stayed in the last segment. Earlier segments keep their
        // spaces.
        let cases = [
            (GameAdapterId::GtaSa, r"Copy IVTrainer.asi to your GTA San Andreas\CLEO folder.", "CLEO"),
            (GameAdapterId::GtaSa, "Copy it into GTA San Andreas/data/maps folder please.", "data/maps"),
            (GameAdapterId::GtaSa, r"Copy it to modloader\MyMod directory.", "modloader/MyMod"),
            (GameAdapterId::GtaSa, "Copy it to the CLEO/cleo_plugins folder.", "CLEO/cleo_plugins"),
            (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\mods\update folders", "mods/update"),
            (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\Main Files", "Main Files"),
        ];
        for (adapter, line, expected) in cases
        {
            assert_eq!(adapter_relative(adapter, line).as_deref(), Some(expected), "{line}");
        }
    }

    #[test]
    fn absolute_readme_paths_map_to_game_relative_targets()
    {
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"copy to x:\Grand Theft Auto V\update\x64\dlcpacks").as_deref(),
            Some("update/x64/dlcpacks")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks).").as_deref(),
            Some("update/x64/dlcpacks"),
            "closing punctuation is not part of the path"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks and copy the files").as_deref(),
            Some("update/x64/dlcpacks"),
            "prose after the path is not part of it"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "mods/update/x64/dlcpacks/mycar").as_deref(),
            Some("mods/update/x64/dlcpacks/mycar")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"X:\Grand Theft Auto V\").as_deref(),
            Some("."),
            "a path naming only the game root is the root, not unknown"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"1:Copy update folder to X:\Grand Theft Auto V\").as_deref(),
            Some("."),
            "an overlay word before the game root names the source, not the destination"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "This mod is for Grand Theft Auto V.").as_deref(),
            None,
            "a prose mention of the game name is not a destination"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaIv, "GTAIV/pc/data").as_deref(),
            Some("pc/data")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaSa, r"x:\Games\GTA San Andreas\data\maps").as_deref(),
            Some("data/maps")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::SaintsRow3, "mods/MyMod/file.vpp_pc").as_deref(),
            Some("mods/MyMod/file.vpp_pc")
        );
    }

    #[test]
    fn ordinary_prose_does_not_invent_a_path_target()
    {
        assert_eq!(adapter_relative(GameAdapterId::GtaSa, "copy the data folder"), None);
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "install the scripts folder manually"),
            None
        );
    }

    fn adapter_relative(adapter: GameAdapterId, line: &str) -> Option<String>
    {
        let root = Path::new("C:/GameRoot");
        return adapter
            .readme_path_target(root, line)
            .and_then(|path| {
                path.strip_prefix(root)
                    .ok()
                    .map(|relative| relative.to_path_buf())
            })
            .map(|path| {
                let relative = path
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                if relative.is_empty()
                {
                    ".".to_string()
                }
                else
                {
                    relative
                }
            });
    }
}
/// How San Andreas readmes rule `ModLoader` out: English, then the readme
/// language packs (Portuguese, Spanish, Russian, Polish). Matched against the
/// readme lowercased in full, so a Cyrillic phrase matches its capitals too.
const SA_MODLOADER_VETO_PHRASES: [&str; 22] = [
    "not compatible with modloader",
    "not compatible with mod loader",
    "not compatible with mod-loader",
    "do not use modloader",
    "don't use modloader",
    "não é compatível com o modloader",
    "não é compatível com modloader",
    "incompatível com o modloader",
    "não use o modloader",
    "não use modloader",
    "nao use modloader",
    "no es compatible con modloader",
    "no es compatible con el modloader",
    "incompatible con modloader",
    "no uses modloader",
    "no use modloader",
    "no usar modloader",
    "не совместим с modloader",
    "несовместим с modloader",
    "не используйте modloader",
    "nie jest kompatybilny z modloaderem",
    "nie używaj modloadera",
];

/// How San Andreas readmes name the method without `ModLoader`, in English and
/// the readme language packs.
const SA_MODLOADER_FREE_PHRASES: [&str; 11] = [
    "without modloader",
    "without mod loader",
    "sem modloader",
    "sem mod loader",
    "sin modloader",
    "sin mod loader",
    "bez modloadera",
    "bez modloader",
    "без modloader",
    "без mod loader",
    "без модлоадер",
];

/// How San Andreas readmes name `ModLoader`, lowercased.
const SA_MODLOADER_NAMES: [&str; 4] = ["modloader", "mod loader", "mod-loader", "модлоадер"];

/// Where San Andreas keeps the player's data inside the game tree: CLEO's
/// per-save-slot script state.
const SA_GAME_TREE_USER_DATA: [&str; 1] = ["CLEO/cleo_saves"];

impl GameAdapterId
{
    /// Folders inside the game tree, relative to its root, where the game or
    /// its script runtime writes the player's data during play. A game save
    /// lives outside the game tree; these do not. An environment is a copy of
    /// the game tree, so a rebuild carries them into the new copy instead of
    /// discarding them with the old one.
    pub(crate) fn game_tree_user_data_folders(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::GtaSa => &SA_GAME_TREE_USER_DATA,
            GameAdapterId::GtaIv
            | GameAdapterId::GtaV
            | GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered => &[],
        };
    }
}
