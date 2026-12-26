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

/// A mission that belongs to one way of doing a heist, and the saved choice
/// that opens it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Approach
{
    pub(super) choice: &'static str,
    pub(super) value: i32,
}

const JEWEL_SMART: Approach = Approach { choice: "INT_HEIST_CHOICE_JEWEL", value: 1 };
const JEWEL_LOUD: Approach = Approach { choice: "INT_HEIST_CHOICE_JEWEL", value: 2 };
const DOCKS_OFFSHORE: Approach = Approach { choice: "INT_HEIST_CHOICE_DOCKS", value: 4 };
const AGENCY_FIRE_CREW: Approach = Approach { choice: "INT_HEIST_CHOICE_AGENCY", value: 6 };
const FINALE_SUBTLE: Approach = Approach { choice: "INT_HEIST_CHOICE_FINALE", value: 8 };
const FINALE_OBVIOUS: Approach = Approach { choice: "INT_HEIST_CHOICE_FINALE", value: 9 };

/// A mission that has objectives, and so a medal. The index is the game's own
/// mission number, the label its short code.
#[derive(Clone, Copy, Debug)]
pub(super) struct MissionResult
{
    pub(super) index: u32,
    pub(super) label: &'static str,
    /// `None` when every game can play the mission.
    pub(super) approach: Option<Approach>,
}

const fn mission(index: u32, label: &'static str) -> MissionResult
{
    return MissionResult { index, label, approach: None };
}

const fn on_approach(index: u32, label: &'static str, approach: Approach) -> MissionResult
{
    return MissionResult { index, label, approach: Some(approach) };
}

pub(super) const MISSION_RESULTS: [MissionResult; 80] = [
    mission(0, "ARM1"),
    mission(1, "ARM2"),
    mission(2, "ARM3"),
    mission(3, "ASS1"),
    mission(4, "ASS2"),
    mission(5, "ASS3"),
    mission(6, "ASS4"),
    mission(7, "ASS5"),
    mission(8, "CAR1"),
    mission(9, "CAR2"),
    mission(10, "CAR3"),
    mission(11, "CAR4"),
    mission(12, "CHN1"),
    mission(13, "CHN2"),
    mission(14, "EXL1"),
    mission(15, "EXL2"),
    mission(16, "EXL3"),
    mission(17, "FAM1"),
    mission(18, "FAM2"),
    mission(19, "FAM3"),
    mission(20, "FAM4"),
    mission(21, "FAM5"),
    mission(22, "FAM6"),
    mission(24, "FINA"),
    mission(25, "FINB"),
    mission(26, "FINC1"),
    mission(29, "FIB1"),
    mission(30, "FIB2"),
    mission(31, "FIB3"),
    mission(33, "FB4P1"),
    mission(34, "FB4P2"),
    mission(36, "FB4P4"),
    mission(37, "FB4P5"),
    mission(38, "FIB4"),
    mission(39, "FIB5"),
    mission(40, "FRA0"),
    mission(41, "FRA1"),
    mission(42, "FRA2"),
    mission(43, "LM1"),
    mission(44, "LS1"),
    mission(45, "MAR1"),
    mission(46, "MIC1"),
    mission(47, "MIC2"),
    mission(48, "MIC3"),
    mission(49, "MIC4"),
    mission(53, "PRO1"),
    mission(59, "SOL1"),
    mission(60, "SOL2"),
    mission(61, "SOL3"),
    mission(62, "TRV1"),
    mission(63, "TRV2"),
    mission(64, "TRV3"),
    mission(65, "TRV4"),
    mission(66, "AH1"),
    mission(67, "AH2"),
    on_approach(68, "AHP1", AGENCY_FIRE_CREW),
    mission(69, "AH3a"),
    mission(70, "AH3b"),
    mission(71, "DH1"),
    mission(72, "DHP1"),
    on_approach(73, "DHP2B", DOCKS_OFFSHORE),
    mission(74, "DH2A"),
    mission(75, "DH2B"),
    mission(76, "FH1"),
    on_approach(78, "FHPRA", FINALE_SUBTLE),
    on_approach(79, "FHPRB", FINALE_OBVIOUS),
    on_approach(80, "FHPC1", FINALE_SUBTLE),
    on_approach(81, "FHPC2", FINALE_SUBTLE),
    on_approach(82, "FHPC3", FINALE_SUBTLE),
    on_approach(83, "FHPD", FINALE_OBVIOUS),
    mission(84, "FH2A"),
    mission(85, "FH2B"),
    mission(86, "JH1"),
    on_approach(87, "JHP1A", JEWEL_SMART),
    on_approach(88, "JHP2A", JEWEL_SMART),
    on_approach(89, "JHP1B", JEWEL_LOUD),
    mission(90, "JH2"),
    mission(91, "RH1"),
    mission(92, "RHP1"),
    mission(93, "RH2"),
];

/// The strangers' missions, by the name of the save member.
pub(super) const STRANGER_RESULTS: [&str; 63] = [
    "RC_ABIGAIL_1", "RC_ABIGAIL_2", "RC_BARRY_1", "RC_BARRY_2", "RC_BARRY_3", "RC_BARRY_3A",
    "RC_BARRY_3C", "RC_BARRY_4", "RC_DREYFUSS_1", "RC_EPSILON_1", "RC_EPSILON_2",
    "RC_EPSILON_3", "RC_EPSILON_4", "RC_EPSILON_5", "RC_EPSILON_6", "RC_EPSILON_7",
    "RC_EPSILON_8", "RC_EXTREME_1", "RC_EXTREME_2", "RC_EXTREME_3", "RC_EXTREME_4",
    "RC_FANATIC_1", "RC_FANATIC_2", "RC_FANATIC_3", "RC_HAO_1", "RC_HUNTING_1", "RC_HUNTING_2",
    "RC_JOSH_1", "RC_JOSH_2", "RC_JOSH_3", "RC_JOSH_4", "RC_MAUDE_1", "RC_MINUTE_1",
    "RC_MINUTE_2", "RC_MINUTE_3", "RC_MRS_PHILIPS_1", "RC_MRS_PHILIPS_2", "RC_NIGEL_1",
    "RC_NIGEL_1A", "RC_NIGEL_1B", "RC_NIGEL_1C", "RC_NIGEL_1D", "RC_NIGEL_2", "RC_NIGEL_3",
    "RC_OMEGA_1", "RC_OMEGA_2", "RC_PAPARAZZO_1", "RC_PAPARAZZO_2", "RC_PAPARAZZO_3",
    "RC_PAPARAZZO_3A", "RC_PAPARAZZO_3B", "RC_PAPARAZZO_4", "RC_RAMPAGE_1", "RC_RAMPAGE_2",
    "RC_RAMPAGE_3", "RC_RAMPAGE_4", "RC_RAMPAGE_5", "RC_THELASTONE", "RC_TONYA_1", "RC_TONYA_2",
    "RC_TONYA_3", "RC_TONYA_4", "RC_TONYA_5",
];

/// The flight school lessons: the save member, and the label in the table.
pub(super) const FLIGHT_LESSONS: [(&str, &str); 12] = [
    ("PSC_Takeoff", "FLIGHT_TAKEOFF"),
    ("PSC_Landing", "FLIGHT_LANDING"),
    ("PSC_Inverted", "FLIGHT_INVERTED"),
    ("PSC_Knifing", "FLIGHT_KNIFE"),
    ("PSC_loopTheLoop", "FLIGHT_LOOP"),
    ("PSC_FlyLow", "FLIGHT_LOW"),
    ("PSC_DaringLanding", "FLIGHT_TOUCHDOWN"),
    ("PSC_planeCourse", "FLIGHT_COURSE"),
    ("PSC_heliCourse", "HELI_COURSE"),
    ("PSC_heliSpeedRun", "HELI_SPEED"),
    ("PSC_parachuteOntoTarget", "SKYDIVING"),
    ("PSC_chuteOntoMovingTarg", "DROP_ZONE"),
];

pub(super) const PROPERTIES: [&str; 16] = [
    "PROPERTY_TOWING_IMPOUND", "PROPERTY_TAXI_LOT", "PROPERTY_ARMS_TRAFFICKING",
    "PROPERTY_SONAR_COLLECTIONS", "PROPERTY_CAR_MOD_SHOP", "PROPERTY_CINEMA_VINEWOOD",
    "PROPERTY_CINEMA_DOWNTOWN", "PROPERTY_CINEMA_MORNINGWOOD", "PROPERTY_GOLF_CLUB",
    "PROPERTY_CAR_SCRAP_YARD", "PROPERTY_WEED_SHOP", "PROPERTY_BAR_TEQUILALA",
    "PROPERTY_BAR_PITCHERS", "PROPERTY_BAR_HEN_HOUSE", "PROPERTY_BAR_HOOKIES",
    "PROPERTY_BAR_STRIP_CLUB",
];

/// Plants that turn the player into a land animal, a bird or a sea animal. The
/// secret plants after them are left out: the game stops recording once these
/// are found.
pub(super) const PEYOTE_PLANTS: [u32; 3] = [15, 6, 6];
