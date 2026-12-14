
/// Bootstrap strategy: the runtime collector, the executable the report names,
/// the entries it checks and which executables must be large-address-aware.
impl GameAdapterId
{
    pub(crate) fn bootstrap_kind(self) -> BootstrapKind
    {
        return match self
        {
            GameAdapterId::GtaIv => BootstrapKind::GtaIv,
            GameAdapterId::GtaV => BootstrapKind::GtaV,
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                BootstrapKind::SaintsRow
            }
            GameAdapterId::GtaSa => BootstrapKind::GtaSa,
        };
    }

    pub(crate) fn runtime_executable(self) -> Option<&'static str>
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => Some("SR2_pc.exe"),
            GameAdapterId::SaintsRow3 => Some("SaintsRowTheThird.exe"),
            GameAdapterId::SaintsRow3Remastered => Some("SRTTR.exe"),
            _ => None,
        };
    }

    pub(crate) fn runtime_checks(self) -> &'static [RuntimeCheckSpec]
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => &[
                // Juiced is the community patch that loads Mods/<folder> content.
                RuntimeCheckSpec {
                    id: "juiced",
                    label: "Juiced patch",
                    relative: "Juiced",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "mods",
                    label: "Loose mods folder",
                    relative: "Mods",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "d3d9",
                    label: "d3d9.dll (proxy/loader)",
                    relative: "d3d9.dll",
                    required: false,
                    directory: false,
                },
                RuntimeCheckSpec {
                    id: "unpatched-backup",
                    label: "Unpatched executable backup",
                    relative: "sr2_pc_unpatched.exe",
                    required: false,
                    directory: false,
                },
                RuntimeCheckSpec {
                    id: "xdelta",
                    label: "Juiced xdelta patcher",
                    relative: "patches/xdelta3.exe",
                    required: false,
                    directory: false,
                },
            ],
            // Legacy SR3 keeps its packed data under packfiles/pc.
            GameAdapterId::SaintsRow3 => &[RuntimeCheckSpec {
                id: "packfiles",
                label: "packfiles/pc data",
                relative: "packfiles/pc",
                required: true,
                directory: true,
            }],
            // Remastered keeps its packed archives under cache/.
            GameAdapterId::SaintsRow3Remastered => &[
                RuntimeCheckSpec {
                    id: "cache",
                    label: "Remastered cache archives",
                    relative: "cache",
                    required: true,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "videos",
                    label: "Game videos",
                    relative: "videos",
                    required: false,
                    directory: true,
                },
                RuntimeCheckSpec {
                    id: "steam-api",
                    label: "steam_api64.dll",
                    relative: "steam_api64.dll",
                    required: false,
                    directory: false,
                },
            ],
            _ => &[],
        };
    }

    /// Executables whose large-address-aware flag the bootstrap report shows;
    /// memory-heavy mods crash without the patch.
    pub(crate) fn large_address_aware_executables(self) -> &'static [&'static str]
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => &["SR2_pc.exe"],
            GameAdapterId::SaintsRow3 => &["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"],
            _ => &[],
        };
    }

    pub(crate) fn large_address_aware_id(self, exe: &str) -> String
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => "laa".to_string(),
            _ => format!(
                "laa-{}",
                exe.trim_end_matches(".exe").to_ascii_lowercase()
            ),
        };
    }

    pub(crate) fn large_address_aware_label(self, exe: &str) -> String
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => "4GB / large-address-aware patch".to_string(),
            _ => format!("{exe} 4GB / LAA patch"),
        };
    }

    pub(crate) fn large_address_aware_missing_detail(self) -> &'static str
    {
        return match self
        {
            GameAdapterId::SaintsRow2 =>
            {
                "not large-address-aware (apply the 4GB patch via Juiced)"
            }
            _ => "not large-address-aware",
        };
    }
}

/// How a live install is adopted in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AdoptStyle
{
    /// Loose game-folder trees adopted as identity roots.
    Loose(&'static [&'static str]),
    /// Saints Row's `Mods/` folders plus the runtime patch's own core content.
    SaintsRow,
    /// GTA SA's ModLoader folders, CLEO scripts and root-level changes.
    ModLoader,
}

/// Adoption strategies: which collector a live install uses, which runtime
/// files an adopted profile must keep visible, whether adopted folders are
/// identity roots, and which `Mods/` folders belong to a runtime patch.
impl GameAdapterId
{
    pub(crate) fn adopt_style(self) -> AdoptStyle
    {
        return match self
        {
            GameAdapterId::GtaIv => AdoptStyle::Loose(&["plugins", "scripts"]),
            GameAdapterId::GtaV => AdoptStyle::Loose(&["mods", "scripts", "lml", "plugins"]),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                AdoptStyle::SaintsRow
            }
            GameAdapterId::GtaSa => AdoptStyle::ModLoader,
        };
    }

    pub(crate) fn adopt_bootstrap_items(self) -> &'static [(&'static str, &'static str)]
    {
        return match self
        {
            GameAdapterId::GtaIv => &[
                ("GTAIV.exe", "GTAIV.exe"),
                ("PlayGTAIV.exe", "PlayGTAIV.exe"),
                ("ASI loader", "dinput8.dll"),
                ("FusionFix", "plugins/GTAIV.EFLC.FusionFix.asi"),
                ("DXVK d3d9", "d3d9.dll"),
                ("DXVK vulkan", "vulkan.dll"),
                ("TLAD", "TLAD"),
                ("TBoGT", "TBoGT"),
            ],
            GameAdapterId::GtaV => &[
                ("GTA5.exe", "GTA5.exe"),
                ("GTA5_Enhanced.exe", "GTA5_Enhanced.exe"),
                ("PlayGTAV.exe", "PlayGTAV.exe"),
                ("ASI loader", "dinput8.dll"),
                ("ASI loader (version.dll)", "version.dll"),
                ("ScriptHookV", "ScriptHookV.dll"),
                ("ScriptHookVDotNet", "ScriptHookVDotNet.asi"),
            ],
            GameAdapterId::SaintsRow2 => &[
                ("SR2_pc.exe", "SR2_pc.exe"),
                ("Patched exe backup", "SR2_pc.exe.bak"),
                ("Juiced patch", "Juiced"),
                ("Juiced launcher", "JuicedSteamXDel.bat"),
            ],
            GameAdapterId::SaintsRow3 => &[
                ("SaintsRowTheThird.exe", "SaintsRowTheThird.exe"),
                ("packfiles/pc", "packfiles/pc"),
            ],
            GameAdapterId::SaintsRow3Remastered => &[
                ("SRTTR.exe", "SRTTR.exe"),
                ("steam_api64.dll", "steam_api64.dll"),
            ],
            GameAdapterId::GtaSa => &[],
        };
    }

    /// Adopted folders keep pointing at the live folder with a direct-managed
    /// root wherever adoption lists game-relative folders (GTA IV/V's loose
    /// trees, every Saints Row's `Mods/<name>`); only SA's ModLoader folders
    /// are modelled as ModLoader-shaped packages. A ModLoader shape on a game
    /// without ModLoader would copy the live folder into `modloader/`.
    pub(crate) fn has_adopt_identity_roots(self) -> bool
    {
        return !matches!(self.adopt_style(), AdoptStyle::ModLoader);
    }

    /// Whether a `Mods/` folder name is the runtime patch's own core content
    /// rather than a user mod (SR2's Juiced patch ships `JUICED - ...` folders).
    pub(crate) fn is_runtime_patch_folder(self, name: &str) -> bool
    {
        if !matches!(self, GameAdapterId::SaintsRow2)
        {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        return lower == "juiced"
            || lower.starts_with("juiced - ")
            || lower.starts_with("juiced-");
    }
}

/// Catalog and loader-policy strategies: which adapter's semantic rules apply
/// to a profile, and whether a game's mod folder needs an external patcher.
impl GameAdapterId
{
    /// The compatibility catalog encodes GTA SA runtime semantics (ModLoader,
    /// CLEO, IMG); another adapter must not match SA rules by coincidence.
    pub(crate) fn has_sa_compatibility_catalog_use(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaSa);
    }

    /// Saints Row 2 only loads `Mods/` content through the Juiced patch; the
    /// other adapters load their mod folders natively.
    pub(crate) fn has_patcher_requirement(self) -> bool
    {
        return matches!(self, GameAdapterId::SaintsRow2);
    }
}

/// Whether a payload source names one file or a folder.
#[derive(Clone, Copy)]
pub(crate) enum SourceShape
{
    File,
    Folder,
}

impl SourceShape
{
    fn is_file(self) -> bool
    {
        return matches!(self, SourceShape::File);
    }
}

/// Unknown top-level payload folders: GTA IV and GTA V have no ModLoader, so a
/// folder the manager does not recognise keeps its own name under the game root
/// (`menyooStuff/` for Menyoo) instead of being flattened. SA and Saints Row
/// route their payloads, so an unknown folder has no automatic target.
impl GameAdapterId
{
    pub(crate) fn unknown_folder_target(
        self,
        game_root: &Path,
        source: &str,
        source_shape: SourceShape,
    ) -> Option<PathBuf>
    {
        let source_is_file = source_shape.is_file();
        let keeps_unknown_folders = matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
        if !keeps_unknown_folders
        {
            return None;
        }
        let source = normalize_path(source);
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if source_is_file || source.is_empty() || source == "."
        {
            return None;
        }
        return Some(game_root.join(&source));
    }
}

/// Package-layout vocabulary strategy: GTA IV and GTA V installs use their own
/// tree names (`common/`, `update/`, `x64/`, ...), so a top-level `Data/` folder
/// in their packages is tool data, not the game tree; nested segments still
/// count for every adapter. GTA SA and Saints Row packages use the SA-style
/// vocabulary from the root.
impl GameAdapterId
{
    pub(crate) fn is_game_directories_below_root_only(self) -> bool
    {
        return matches!(self, GameAdapterId::GtaIv | GameAdapterId::GtaV);
    }
}

/// Refuse content a manager export made for another game: a profile bundle's
/// or a `.wrap`'s install targets are the folders of the game it names, which
/// `game_root`'s game does not read. Content naming no game, one this build
/// does not know, or a folder no game is detected in is not refused.
pub(crate) fn refuse_content_for_another_game(made_for: Option<&str>, game_root: &Path, what: &str) -> Result<(), AppError>
{
    let made_for = made_for.and_then(GameAdapterId::from_key);
    let (Some(made_for), Some(install)) = (made_for, discover_install_at(game_root)) else {
        return Ok(());
    };
    if made_for == install.adapter
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "this {what} is for {}, and {} is a {} folder; import it into a {} folder",
        made_for.display_name(),
        game_root.display(),
        install.adapter.display_name(),
        made_for.display_name()
    )));
}

pub(crate) use crate::game_strategies::{SaveScanKind, SaveSnapshotKind};
