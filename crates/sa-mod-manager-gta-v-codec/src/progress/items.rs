//! The fixed item order of every progress section.
//!
//! The labels are the text keys the save's own completion list stores with each
//! entry. Their order here is the item order `packages/gta-v/progress.toml`
//! relies on, so a change here needs a new table marker. The groups, names and
//! sources are listed in `docs/formats/gta-v-save.md`.

pub(super) const MISSIONS: [&str; 69] = [
    "M_ARM1", "M_ARM2", "M_ARM3", "M_CAR1", "M_CAR2", "M_CAR3", "M_CAR4", "M_CHN1", "M_CHN2",
    "M_EXL1", "M_EXL2", "M_EXL3", "M_FAM1", "M_FAM2", "M_FAM3", "M_FAM4", "M_FAM5", "M_FAM6",
    "M_FIB1", "M_FIB2", "M_FIB3", "M_FB4P1", "M_FB4P2", "M_FB4P3", "M_FB4P4", "M_FB4P5",
    "M_FIB4", "M_FIB5", "M_FRA0", "M_FRA1", "M_FRA2", "M_LM1", "M_LS1", "M_MIC1", "M_MIC2",
    "M_MIC3", "M_MIC4", "M_PRO1", "M_MAR1", "M_SOL1", "M_SOL2", "M_SOL3", "M_TRV1", "M_TRV2",
    "M_TRV3", "M_TRV4", "M_AH1", "M_AH2", "M_AH3a", "FHPB", "M_FH1", "M_FH2a", "M_JH1",
    "SC_JWL_P_CHOICE", "M_JH2A", "M_RHP1", "M_RH1", "M_RH2", "DHP1", "M_DH1", "M_DH2A",
    "SC_FINP1_CHOICE", "SC_FINP2_CHOICE", "SC_FIN_K_CHOICE", "ASS1", "ASS2", "ASS3", "ASS4",
    "ASS5",
];

pub(super) const HOBBIES: [&str; 42] = [
    "SC_MG_OFF1", "SC_MG_OFF2", "SC_MG_OFF3", "SC_MG_OFF4", "SC_MG_OFF5", "SC_MG_OFF6",
    "SC_MG_SHHAN", "SC_MG_SHSUB", "SC_MG_SHRIF", "SC_MG_SHLMG", "SC_MG_SHHVY", "SC_MG_SHSHO",
    "SC_MG_TENN", "SC_MG_GOLF", "SC_MG_BJUM", "SC_MG_SKYD", "SC_MG_DART", "SC_MG_STRP",
    "SC_MG_SNCA", "SC_MG_SSC", "SC_MG_SCAA", "SC_MG_SCAB", "SC_MG_SRCC", "SC_MG_SRAP",
    "SC_MG_SRFW", "SC_MG_SRVC", "SC_MG_SRLS", "SC_MG_TRI1", "SC_MG_TRI2", "SC_MG_TRI3",
    "SC_MGPS1", "SC_MGPS2", "SC_MGPS3", "SC_MGPS4", "SC_MGPS5", "SC_MGPS6", "SC_MGPS7",
    "SC_MGPS8", "SC_MGPS9", "SC_MGPS10", "SC_MGPS11", "SC_MGPS12",
];

pub(super) const STRANGERS: [&str; 20] = [
    "SC_RC_OME1", "SC_RC_OME2", "SC_RC_DRE1", "SC_RC_BA3", "SC_RC_BA4", "SC_RC_EXT1",
    "SC_RC_EXT2", "SC_RC_EXT3", "SC_RC_EXT4", "SC_RC_FAN3", "SC_RC_PA1", "SC_RC_PA2",
    "SC_RC_PA3", "SC_RC_PA4", "SC_RC_HAO1", "SC_RC_TON1", "SC_RC_TON2", "SC_RC_TON3",
    "SC_RC_TON4", "SC_RC_TON5",
];

pub(super) const RANDOM_EVENTS: [&str; 60] = [
    "RE8A", "RE8B", "RE66", "RE28", "RE32A", "RE35", "RE25", "RE44A", "RE44B", "RE1A", "RE1B",
    "RE2A", "RE3A", "RE3B", "RE15A", "RE15B", "RE15C", "RE6", "RE7", "RE11A", "RE11B", "RE12A",
    "RE12B", "RE13A", "RE13B", "RE14A", "RE16", "RE18", "RE20", "RE21", "RE4A", "RE22",
    "RE24A", "RE24B", "RE29", "RE31A", "RE31B", "RE31C", "RE31E", "RE62", "RE37A", "RE37B",
    "RE37C", "RE49A", "RE49B", "RE49D", "RE49E", "RE49F", "RE49G", "RE49H", "RE49I", "RE49J",
    "RE49K", "RE51A", "RE51B", "RE52", "RE9", "RE67", "RE68", "RE69",
];

pub(super) const MISCELLANEOUS: [&str; 12] = [
    "SC_CO_UFOP1", "SC_CO_DLS1", "SC_MSC_CIN", "SC_MSC_STJ", "SC_MSC_BRG", "SC_MSC_KFT",
    "SC_MSC_PPY", "SC_MSC_VEH", "SC_MSC_CHP", "SC_MSC_BOO", "SC_MSC_HKR", "SC_MSC_HLD",
];

pub(super) const FRIENDS: [&str; 4] = [
    "SC_FR_BAR", "SC_FR_CIN", "SC_FR_DAR", "SC_FR_STR",
];

pub(super) const OPTIONAL_STRANGERS: [&str; 33] = [
    "SC_RC_BA1", "SC_RC_BA2", "SC_RC_EPS1", "SC_RC_EPS2", "SC_RC_EPS3", "SC_RC_EPS4",
    "SC_RC_EPS5", "SC_RC_EPS6", "SC_RC_EPS7", "SC_RC_EPS8", "SC_RC_FAN1", "SC_RC_FAN2",
    "SC_RC_JOS1", "SC_RC_JOS2", "SC_RC_JOS3", "SC_RC_JOS4", "SC_RC_MIN1", "SC_RC_MIN2",
    "SC_RC_MIN3", "SC_RC_NI1", "SC_RC_NI1A", "SC_RC_NI1B", "SC_RC_NI1C", "SC_RC_NI1D",
    "SC_RC_NI2", "SC_RC_NI3", "SC_RC_MAU1", "SC_RC_SAS1", "SC_RC_ABI1", "SC_RC_MRS1",
    "SC_RC_MRS2", "SC_RC_HUN1", "SC_RC_HUN2",
];

pub(super) const OPTIONAL_ACTIVITIES: [&str; 13] = [
    "SC_MSC_DIV", "SC_MSC_SON", "SC_MSC_YOG", "SC_MSC_CAB", "SC_MSC_WSH", "SC_MSC_FRG",
    "SC_MSC_CLT", "SC_MSC_MOD", "SC_MSC_BRB", "SC_MSC_TAT", "SC_MSC_GUN", "SC_MSC_WTV",
    "SC_MSC_STK",
];

/// Bits of the three bridge words that stand for knife flights; every other
/// used bit is a flight under a bridge.
pub(super) const KNIFE_FLIGHT_BITS: [u32; 15] =
    [33, 34, 35, 36, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60];

/// Bits of the three bridge words the game's flight script can set for a
/// flight under a bridge.
pub(super) const BRIDGE_BITS: [u32; 53] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 61, 62, 63, 64,
    67, 68, 69,
];

/// Bits of the wildlife word, one per animal, in the order of the names in
/// `packages/gta-v/progress.toml`.
pub(super) const WILDLIFE_BITS: [u32; 20] =
    [4, 5, 6, 7, 8, 9, 10, 11, 14, 16, 18, 19, 21, 22, 23, 24, 25, 26, 29, 31];

/// The game's own counters, in the order the table stores them.
pub(super) const COUNTERS: [&str; 19] = [
    "NUM_MISSIONS_COMPLETED",
    "NUM_MISSIONS_AVAILABLE",
    "NUM_MINIGAMES_COMPLETED",
    "NUM_MINIGAMES_AVAILABLE",
    "NUM_RNDPEOPLE_COMPLETED",
    "NUM_RNDPEOPLE_AVAILABLE",
    "NUM_RNDEVENTS_COMPLETED",
    "NUM_RNDEVENTS_AVAILABLE",
    "NUM_MISC_COMPLETED",
    "NUM_MISC_AVAILABLE",
    "NUM_HIDDEN_PACKAGES_0",
    "NUM_HIDDEN_PACKAGES_1",
    "NUM_HIDDEN_PACKAGES_2",
    "NUM_HIDDEN_PACKAGES_3",
    "NUM_HIDDEN_PACKAGES_4",
    "USJS_FOUND",
    "USJS_COMPLETED",
    "SP_UNDER_THE_BRIDGE_COUNT",
    "SP_KNIFE_FLIGHTS_COUNT",
];
