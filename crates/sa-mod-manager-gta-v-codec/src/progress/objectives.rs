//! What the game asks for in a mission before it gives the gold medal: each objective
//! has a statistic of its own with the best result so far, whichever run it was in.
//!
//! The statistic holds the result and 1 more, and 0 before there is one. The limits
//! are in the package; the scripts that prove both are listed in
//! `docs/formats/gta-v-save.md`.

use super::int_stat;
use super::results::Results;
use crate::jooat::stat_hash;
use crate::pso::Container;

/// The objectives of the story, by the number of the mission in `MF_MISSION_ARRAY`.
/// Three that the script knows have no statistic in any save: the time of Complications,
/// the accuracy on the freighter and the time of the gold drop.
const STORY: [(u32, &[&str]); 79] = [
    (0, &["MS_ARM1_NOSCRATCH", "MS_ARM1_SPECIAL_ABILITY_TIME", "MS_ARM1_WINNER", "MS_ARM1_HIT_ALIENS"]),
    (1, &["MS_ARM2_TIME", "MS_ARM2_PETROL_FIRE", "MS_ARM2_HEADSHOTS", "MS_ARM2_ACCURACY"]),
    (2, &["MS_ARM3_DAMAGE", "MS_ARM3_GARDEN_KO"]),
    (3, &["MS_ASS1_MIRROR_SNIPER_USED"]),
    (4, &["MS_ASS2_MIRROR_QUICKBOOL"]),
    (5, &["MS_ASS3_MIRROR_CLEAN_ESCAPE"]),
    (6, &["MS_ASS4_MIRROR_HIT_AND_RUN"]),
    (7, &["MS_ASS5_MIRROR_NO_FLY"]),
    (
        8,
        &[
            "MS_CS1_DROVE_BETWEEN_TRUCKS", "MS_CS1_DROVE_BETWEEN_BUSES", "MS_CS1_DROVE_THROUGH_TUNNEL",
            "MS_CS1_TIME", "MS_CS1_SPECIAL_USED",
        ],
    ),
    (9, &["MS_CS2_NO_SCRATCH", "MS_CS2_EAVESDROPPER", "MS_CS2_SCANMAN"]),
    (
        10,
        &[
            "MS_CS3_NO_SCRATCH", "MS_CS3_FASTEST_SPEED", "MS_CS3_ACTOR_KNOCKOUT", "MS_CS3_EJECTOR_SEAT_USED",
            "MS_CS3_RAN_OVER_ACTOR_AGAIN",
        ],
    ),
    (11, &["MS_CS4_TIME", "MS_CS4_NO_SCRATCH", "MS_CS4_SHREDS"]),
    (12, &["MS_CHI1_BODY_COUNT", "MS_CHI1_UNMARKED", "MS_CHI1_VEHICLES_DESTROYED", "MS_CHI1_TIME"]),
    (13, &["MS_CHI2_HEADSHOTS", "MS_CHI2_UNMARKED", "MS_CHI2_ONE_SHOT_TWO_KILLS", "MS_CHI2_ACCURACY"]),
    (14, &["MS_EXL1_ACCURACY", "MS_EXL1_BAIL_IN_CAR"]),
    (15, &["MS_EXL2_ACCURACY", "MS_EXL2_TIME", "MS_EXL2_HEADSHOTS", "MS_EXL2_ANIMAL_KILLED"]),
    (16, &["MS_EXL3_TIME", "MS_EXL3_FASTEST_SPEED", "MS_EXL3_JUMPED_AT_FIRST_OPPERTU"]),
    (17, &["MS_FAM1_QUICK_CATCH", "MS_FAM1_NOSCRATCH"]),
    (18, &["MS_FAM2_FASTEST_SPEED", "MS_FAM2_FELL_OFF_BIKE", "MS_FAM2_FAST_SWIM"]),
    (19, &["MS_FAM3_NOSCRATCH", "MS_FAM3_TIME", "MS_FAM3_VEHICLE_KILLS"]),
    (20, &["MS_FAM4_LORRY_SPEED", "MS_FAM4_GOT_TOO_FAR_FROM_LAZ", "MS_FAM4_COORD_KO", "MS_FAM4_TRUCK_UNHOOKED"]),
    (21, &["MS_FAM5_TIME", "MS_FAM5_WARRIOR_POSE", "MS_FAM5_TRIANGLE_POSE", "MS_FAM5_SUN_SALUTATION_POSE"]),
    (22, &["MS_FAM6_TIME"]),
    (24, &["MS_FINA_KILLTREV"]),
    (25, &["MS_FINB_KILLMIC"]),
    (
        26,
        &[
            "MS_FIN_TIME", "MS_FIN_HEADSHOTS", "MS_FIN_ACCURACY", "MS_FIN_CHENG_BOMBER",
            "MS_FIN_HAINES_HEADSHOT", "MS_FIN_STRETCH_STRONGARM",
        ],
    ),
    (29, &["MS_FBI1_ACCURACY", "MS_FBI1_HEADSHOTS", "MS_FBI1_TIME", "MS_FBI1_SPECKILLS", "MS_FBI1_UNMARKED"]),
    (30, &["MS_FBI2_TIME", "MS_FBI2_ACCURACY", "MS_FBI2_HEADSHOTS"]),
    (
        31,
        &[
            "MS_FBI3_HEART_STOPPED", "MS_FBI3_ELECTROCUTION", "MS_FBI3_TOOTH", "MS_FBI3_WRENCH",
            "MS_FBI3_WATERBOARD",
        ],
    ),
    (33, &["MS_FBI4P1_TIME_TAKEN", "MS_FBI4P1_VEHICLE_DAMAGE", "MS_FBI4P1_MAX_SPEED"]),
    (34, &["MS_FBI4P2_TIME_TAKEN", "MS_FBI4P2_VEHICLE_DAMAGE", "MS_FBI4P2_MAX_SPEED"]),
    (36, &["MS_FBI4P4_FACE_TIME", "MS_FBI4P4_CLICHE"]),
    (37, &["MS_FBI4P5_QUICK_SHOPPER", "MS_FBI4P5_UNITED_COLOURS"]),
    (38, &["MS_FBI4_HELISHOT", "MS_FBI4_HEADSHOTS", "MS_FBI4_ACCURACY", "MS_FBI4_SWITCHES"]),
    (39, &["MS_FBI5_STUNS", "MS_FBI5_HEADSHOTS", "MS_FBI5_ACCURACY", "MS_FBI5_TIME"]),
    (40, &["MS_FRA0_NOSCRATCH", "MS_FRA0_DOGCAM", "MS_FRA0_SPECIAL_ABILITY_TIME"]),
    (41, &["MS_FRA1_TIME", "MS_FRA1_ACCURACY", "MS_FRA1_HEADSHOTS"]),
    (42, &["MS_FRA2_HEADSHOTS", "MS_FRA2_ACCURACY", "MS_FRA2_SWITCHES", "MS_FRA2_TIME"]),
    (43, &["MS_LAM1_ACCURACY", "MS_LAM1_HEADSHOTS", "MS_LAM1_UNMARKED", "MS_LAM1_TIME"]),
    (44, &["MS_LES1A_TIME", "MS_LES1A_CLEAR_POPUPS"]),
    (45, &["MS_MAR1_FASTEST_SPEED", "MS_MAR1_FELL_OFF_THE_BIKE", "MS_MAR1_ONE_SHOT", "MS_MAR1_TIME"]),
    (46, &["MS_MIC1_TIME", "MS_MIC1_HEADSHOTS", "MS_MIC1_ACCURACY"]),
    (
        47,
        &[
            "MS_MIC2_TIMES_SWITCHED", "MS_MIC2_ACCURACY", "MS_MIC2_HEADSHOTS", "MS_MIC2_MIKE_RESCUE_TIMER",
            "MS_MIC2_WAYPOINT_USED",
        ],
    ),
    (48, &["MS_MIC3_TIME", "MS_MIC3_HEADSHOTS", "MS_MIC3_HELIKILL"]),
    (49, &["MS_MIC4_TIME", "MS_MIC4_MAX_SPEED", "MS_MIC4_HEADSHOTS", "MS_MIC4_HEADSHOT_RESCUE"]),
    (59, &["MS_SOL1_TIME", "MS_SOL1_SILENT_TAKEDOWNS", "MS_SOL1_BRAWL_DAMAGE", "MS_SOL1_PERFECT_LANDING"]),
    (60, &["MS_SOL2_TIME"]),
    (61, &["MS_SOL3_TIME", "MS_SOL3_MAX_SPEED", "MS_SOL3_COP_LOSS_TIME", "MS_SOL3_NEWS_HELI_CAM_TIME"]),
    (
        62,
        &[
            "MS_TRV1_NO_SURVIVORS", "MS_TRV1_HEADSHOTS", "MS_TRV1_TIME", "MS_TRV1_TRAILER_DAMAGE",
            "MS_TRV1_BIKERS_KILLED_BEFORE_LO",
        ],
    ),
    (
        63,
        &[
            "MS_TRV2_HEADSHOTS", "MS_TRV2_TIME", "MS_TRV2_RACEBACK_WON", "MS_TRV2_UNDERBRIDGES",
            "MS_TRV2_ALL_BIKERS_KILLED_ON_WI",
        ],
    ),
    (64, &["MS_TRV3_HEADSHOTS", "MS_TRV3_NOT_DETECTED", "MS_TRV3_UNMARKED", "MS_TRV3_ALL_TRAILERS_AT_ONCE"]),
    (65, &["MS_TRV4_TIME"]),
    (66, &["MS_AH1_EAGLE_EYE", "MS_AH1_MISSED_A_SPOT", "MS_AH1_CLEANED_OUT"]),
    (67, &["MS_AH2_QUICK_GETAWAY"]),
    (68, &["MS_AHP1_TRUCKCALLED", "MS_AHP1_NOSCRATCH"]),
    (69, &["MS_AH3A_TIME", "MS_AH3A_OXYGEN_REMAINING", "MS_AH3A_FLOOR_MOP_TIME", "MS_AH3A_ABSEIL_TIME"]),
    (
        70,
        &[
            "MS_AH3B_INNOCENTS_KILLED", "MS_AH3B_HEADSHOTS", "MS_AH3B_ACCURACY", "MS_AH3B_LANDING_ACCURACY",
            "MS_AH3B_HACKING_TIME", "MS_AH3B_TIME",
        ],
    ),
    (
        71,
        &[
            "MS_DH1_TIME", "MS_DH1_EMPLOYEE_OF_THE_MONTH", "MS_DH1_PERFECT_SURVEILLANCE",
            "MS_DH1_HONEST_DAYS_WORK",
        ],
    ),
    (72, &["MS_DHP1_TIME", "MS_DHP1_NO_BOARDING"]),
    (73, &["MS_DHP2_TIME"]),
    (74, &["MS_DH2A_HEADSHOTS", "MS_DH2A_STEALTH_KILLS", "MS_DH2A_TIME_TO_FIND_CONTAINER", "MS_DH2A_NO_ALARMS"]),
    (
        75,
        &[
            "MS_DH2B_TIME_TO_FIND_CONTAINER", "MS_DH2B_TIME", "MS_DH2B_KILLED_ALL_MERRYWEATHER",
            "MS_DH2B_ESCAPE_TIME",
        ],
    ),
    (
        76,
        &[
            "MS_FH1_PERFECT_DISTANCE", "MS_FH1_FIND_HOLE_TIME", "MS_FH1_UNDER_BRIDGE",
            "MS_FH1_THROUGH_TUNNEL", "MS_FH1_TIME",
        ],
    ),
    (78, &["MS_FHPA_ESCAPE_TIME", "MS_FHPA_DAMAGE_TO_WAGON"]),
    (79, &["MS_FHPB_SNEAK_THIEF", "MS_FHPB_TIME"]),
    (80, &["MS_FINPC1_MAPPED", "MS_FINPC1_CAR_DAMAGE", "MS_FINPC1_MOD_GAUNTLET"]),
    (81, &["MS_FINPC2_MAPPED", "MS_FINPC2_CAR_DAMAGE", "MS_FINPC2_MOD_GAUNTLET"]),
    (82, &["MS_FINPC3_MAPPED", "MS_FINPC3_CAR_DAMAGE", "MS_FINPC3_MOD_GAUNTLET"]),
    (83, &["MS_FINPD_TIME", "MS_FINPD_UNDETECTED"]),
    (84, &["MS_FH2A_HEADSHOTS", "MS_FH2A_TRAFFIC_LIGHT_CHANGES", "MS_FH2A_ACCURACY"]),
    (85, &["MS_FH2B_HEADSHOTS", "MS_FH2B_TIME", "MS_FH2B_ACCURACY"]),
    (86, &["MS_JH1_TIME", "MS_JH1_PERFECT_PIC"]),
    (87, &["MS_JHP1A_SNEAKY_PEST"]),
    (88, &["MS_JHP2A_LOOSE_CARGO"]),
    (89, &["MS_JHP1B_SWIFT_GETAWAY"]),
    (90, &["MS_JH2A_CASE_GRAB_TIME", "MS_JH2A_FRANKLIN_BIKE_DAMAGE", "MS_JH2A_CASES_SMASHED"]),
    (91, &["MS_RH1_LEISURELY_DRIVE", "MS_RH1_WINNER"]),
    (92, &["MS_RH1P_HEADSHOTS", "MS_RH1P_CONVOY_STOPPED"]),
    (93, &["MS_RH2_BULLETS_FIRED", "MS_RH2_ACCURACY", "MS_RH2_TIME", "MS_RH2_COLLATERAL_DAMAGE"]),
];

/// Those of the strangers' missions, which every save can play.
const STRANGERS: [&str; 82] = [
    "MS_BA1_DAMAGE_TAKEN", "MS_BA1_KILLCHAIN", "MS_BA2_VANS_DESTROYED", "MS_BA2_DANCING_CLOWNS_KILLED",
    "MS_BA3A_DELIVERY_TIME", "MS_BA3A_AVOID_STAKEOUT", "MS_BA3C_STASH_UNHOOKED", "MS_BA3C_DELIVERY_TIME",
    "MS_DR1_DREYFUSS_KILLED", "MS_EP4_ARTIFACT_DETECTOR_USED", "MS_EP6_PERFECT_LANDING",
    "MS_EP6_UNDER_BRIDGE", "MS_EP8_SECURITY_WIPED_OUT", "MS_EP8_MONEY_STOLEN", "MS_EXT1_FALL_TIME",
    "MS_EXT1_BIG_AIR", "MS_EXT1_RACE_WON", "MS_EXT2_LEAP_FROM_ATV_TO_WATER", "MS_EXT2_NUMBER_OF_SPINS",
    "MS_EXT3_DARE_DEVIL", "MS_EXT3_PERFECT_LANDING", "MS_EXT4_FALL_SURVIVED", "MS_FA1_SHORTCUT_USED",
    "MS_FA2_BUMPED_INTO_MARY_ANN", "MS_FA2_QUICK_WIN", "MS_FA3_SHORTCUT_USED", "MS_HAO1_FASTEST_LAP",
    "MS_HAO1_RACE_TIME", "MS_HAO1_COLLISIONS", "MS_HU1_TWO_COYOTES_KILLED_IN_ON",
    "MS_HU1_TYRE_SHOOTING_ACCURACY", "MS_HU1_HIT_EACH_SATELLITE_FIRST", "MS_HU2_DETECTED_BY_ELK",
    "MS_HU2_ELK_HEADSHOTS", "MS_JO2_JOSH_MELEED", "MS_JO2_STOPPED_IN_TIME",
    "MS_JO3_ESCAPE_WITHOUT_ALERTING_", "MS_JO3_POUR_FUEL_IN_ONE_GO", "MS_JO4_JOSH_KILLED_BEFORE_ESCAP",
    "MS_JO4_ESCAPE_IN_PARKED_COP_CAR", "MS_MIN1_VEHICLE_TAKEN_AFTER_STU", "MS_MIN1_FAST_STOP",
    "MS_MIN2_FIRST_CAPTURE", "MS_MIN2_SECOND_CAPTURE", "MS_MIN2_STUNNED_ALL", "MS_MIN3_STUNNED_AND_KILLED",
    "MS_MIN3_KILL_BEFORE_ESCAPE", "MS_NI1A_PLAYER_DAMAGE_DURING_BR", "MS_NI1A_ENTOURAGE",
    "MS_NI1B_GARDENER_TAKEN_OUT", "MS_NI1B_CLOTHES_TAKEN_NO_ALERTS", "MS_NI1C_PLAYER_GOT_TOO_FAR_FROM",
    "MS_NI1D_GOLF_CLUB_STOLEN_IN_TIM", "MS_NI1D_HEADSHOTTED_STANKY", "MS_NI1D_KILLED_STANKY_AND_GUARD",
    "MS_NI2_GOT_TOO_FAR_AWAY_FROM_NA", "MS_NI2_HARM_IN_HOSPITAL_DRIVE_T", "MS_NI2_VEHICLE_DAMAGE",
    "MS_NI3_BAILED_AT_LAST_MOMENT", "MS_NI3_REVERSED_TO_KILL", "MS_PAP1_TAKEN_OUT_IN_ONE_SWING",
    "MS_PAP1_PICTURES_SNAPPED", "MS_PAP2_POOL_JUMP", "MS_PAP2_FACE_RECOG_PERCENT", "MS_PAP3A_FAR_FROM_POPPY",
    "MS_PAP3A_PHOTO_IN_CUFFS", "MS_PAP3B_PHOTO_SPOTTED", "MS_PAP3B_PHOTO_OF_USE",
    "MS_PAP4_ENTIRE_CREW_KILLED_IN_O", "MS_TLO_WOUNDS", "MS_TLO_AMBIENT_ANIMAL_KILLS",
    "MS_TLO_TO_SITE_ON_FOOT", "MS_TON1_TIME", "MS_TON1_UNHOOK", "MS_TON2_TIME", "MS_TON2_UNHOOK",
    "MS_TON3_TIME", "MS_TON3_UNHOOK", "MS_TON4_TIME", "MS_TON4_UNHOOK", "MS_TON5_TIME", "MS_TON5_UNHOOK",
];

/// How many objectives there are.
pub(super) const OBJECTIVES: usize = {
    let mut count = STRANGERS.len();
    let mut missions: &[(u32, &[&str])] = &STORY;
    while let [(_, names), others @ ..] = missions
    {
        count += names.len();
        missions = others;
    }
    count
};

/// The best result of one objective.
#[derive(Clone, Copy, Default)]
pub(crate) struct Objective
{
    /// The hash of its statistic, 0 when this save cannot play the mission: only one
    /// of two approaches, or one of three endings, can be played again.
    pub(super) stat: u32,
    pub(super) best: Option<i32>,
}

/// Every objective in the order above, or none for a save without the statistics.
pub(super) fn read(container: &Container<'_>, results: &Results) -> Vec<Objective>
{
    let story = STORY.iter().flat_map(|(mission, names)| {
        let can_be_played = results.can_be_played(*mission);
        return names.iter().map(move |name| return (*name, can_be_played));
    });
    let strangers = STRANGERS.iter().map(|name| return (*name, true));
    let objectives: Vec<Objective> = story
        .chain(strangers)
        .map(|(name, can_be_played)| {
            return Objective { stat: if can_be_played { stat_hash(name) } else { 0 }, best: int_stat(container, name) };
        })
        .collect();
    let is_recorded = objectives.iter().any(|objective| return objective.best.is_some());
    return if is_recorded { objectives } else { Vec::new() };
}
