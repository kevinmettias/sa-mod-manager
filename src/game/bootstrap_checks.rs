//! Bootstrap verification strategy: the runtime collector, the runtime-layer entries checked and the large-address-aware executables.

#[cfg(test)]
use super::GameAdapterId;

/// Which runtime-layer collector a game's bootstrap verification uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BootstrapKind
{
    GtaIv,
    GtaV,
    SaintsRow,
    GtaSa,
}

impl BootstrapKind
{
    pub(crate) const ALL: [BootstrapKind; 4] = [
        BootstrapKind::GtaIv,
        BootstrapKind::GtaV,
        BootstrapKind::SaintsRow,
        BootstrapKind::GtaSa,
    ];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            BootstrapKind::GtaIv => "gta-iv",
            BootstrapKind::GtaV => "gta-v",
            BootstrapKind::SaintsRow => "saints-row",
            BootstrapKind::GtaSa => "gta-sa",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| kind.id() == id);
    }
}

/// One runtime-layer entry a bootstrap report checks: a file or folder the
/// game needs to load mods (an executable, a loader DLL, a pack tree).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeCheckSpec
{
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) relative: &'static str,
    pub(crate) required: bool,
    pub(crate) directory: bool,
}

/// Bootstrap strategy: the runtime collector, the executable the report names,
/// the entries it checks and which executables must be large-address-aware.
impl GameAdapterId
{
    /// The bootstrap strategy this adapter's selected
    /// `StrategySelection.bootstrap` names. Execution routes through it, so
    /// the strategy reported for a variant is the one that runs.
    pub(crate) fn bootstrap_kind(self) -> BootstrapKind
    {
        let selected = self.strategy_selection().bootstrap;
        return BootstrapKind::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown bootstrap strategy `{selected}`; using its default",
                self.as_str()
            );
            return self.default_bootstrap_kind();
        });
    }

    fn default_bootstrap_kind(self) -> BootstrapKind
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
