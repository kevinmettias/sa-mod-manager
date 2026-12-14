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
            GameAdapterId::GtaSa => &[
                "not compatible with modloader",
                "not compatible with mod loader",
                "not compatible with mod-loader",
                "do not use modloader",
                "don't use modloader",
            ],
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
            // The readme language packs (Portuguese, Spanish, Polish,
            // Russian) name the method without the loader their own way.
            GameAdapterId::GtaSa => &[
                "without modloader", "without mod loader",
                "sem modloader", "sem mod loader",
                "sin modloader", "sin mod loader",
                "bez modloadera", "bez modloader",
                "без modloader", "без mod loader", "без модлоадер",
            ],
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
            GameAdapterId::GtaSa => &["modloader", "mod loader", "mod-loader", "модлоадер"],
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
