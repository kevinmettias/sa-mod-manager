//! Where missions, schools, jobs and challenges start.
//!
//! The scripts of the main file wait until the player stands at a start marker,
//! show the title and launch the mission. So the place of a mission is the last
//! marker its script asks about before the title. A mission with two starts,
//! such as House Party, is placed at the first.

use Sign::{OnFoot, Title, Vehicle};

use super::Marker;
use super::script::{
    Argument, Call, IS_IN_VEHICLE, IS_NEAR, IS_NEAR_ON_FOOT, SHOW_TITLE, Script,
};

/// The starts that one named script waits for.
pub(super) struct Strand
{
    script: &'static str,
    /// The checklist item and what tells its start from the others.
    starts: &'static [(&'static str, Sign)],
}

pub(super) enum Sign
{
    /// The text key of the title shown at the start.
    Title(&'static str),
    /// The model of the vehicle that is taken to the start marker.
    Vehicle(i32),
    /// The script has one start marker, for a player on foot.
    OnFoot,
}

pub(super) const LOS_SANTOS: &[Strand] = &[
    Strand {
        script: "INT",
        starts: &[("big-smoke", Title("INTRO_1")), ("ryder", Title("INTRO_2"))],
    },
    Strand {
        script: "SWEET",
        starts: &[
            ("tagging-up-turf", Title("SWEET_1")),
            ("cleaning-the-hood", Title("SWEET1B")),
            ("drive-thru", Title("SWEET_3")),
            ("nines-and-aks", Title("SWEET_2")),
            ("drive-by", Title("SWEET_4")),
            ("sweets-girl", Title("SWEET_5")),
            ("cesar-vialpando", Title("SWEET_6")),
            ("los-sepulcros", Title("SWEET_7")),
            ("doberman", Title("CRASH_2")),
        ],
    },
    Strand {
        script: "SMOKE",
        starts: &[
            ("og-loc", Title("SMOKE_1")),
            ("running-dog", Title("SMOKE_2")),
            ("wrong-side-of-the-tracks", Title("SMOKE_3")),
            ("just-business", Title("SMOKE_4")),
        ],
    },
    Strand {
        script: "RYDER",
        starts: &[
            ("home-invasion", Title("RYDER_1")),
            ("catalyst", Title("RYDER_3")),
            ("robbing-uncle-sam", Title("RYDER_2")),
        ],
    },
    Strand {
        script: "STRAP",
        starts: &[
            ("lifes-a-beach", Title("STRAP_1")),
            ("madd-doggs-rhymes", Title("STRAP_2")),
            ("management-issues", Title("STRAP_3")),
            ("house-party", Title("STRAP_4")),
        ],
    },
    Strand {
        script: "CRASH",
        starts: &[("burning-desire", Title("CRASH_1")), ("gray-imports", Title("CRASH_3"))],
    },
    Strand {
        script: "LA1FIN",
        starts: &[
            ("reuniting-the-families", Title("LA1FIN1")),
            ("the-green-sabre", Title("LA1FIN2")),
        ],
    },
];

/// Catalina's robberies start at the four places her first mission offers.
pub(super) const BADLANDS: &[Strand] = &[
    Strand {
        script: "BCRASH",
        starts: &[("badlands", Title("BCRASH1"))],
    },
    Strand {
        script: "CATALIN",
        starts: &[
            ("local-liquor-store", Title("CAT_1")),
            ("small-town-bank", Title("CAT_2")),
            ("tanker-commander", Title("CAT_3")),
            ("against-all-odds", Title("CAT_4")),
        ],
    },
    Strand {
        script: "TRU",
        starts: &[
            ("body-harvest", Title("TRUTH_1")),
            ("are-you-going-to-san-fierro", Title("TRUTH_2")),
        ],
    },
];

pub(super) const SAN_FIERRO: &[Strand] = &[
    Strand {
        script: "GARAGE",
        starts: &[
            ("wear-flowers-in-your-hair", Title("GAR_1")),
            ("deconstruction", Title("GAR_2")),
        ],
    },
    Strand {
        script: "SCRASH",
        starts: &[("555-we-tip", Title("SCRA_1")), ("snail-trail", Title("SCRA_2"))],
    },
    Strand {
        script: "WUZI",
        starts: &[
            ("mountain-cloud-boys", Title("WUZI_1")),
            ("ran-fa-li", Title("FAR_4")),
            ("lure", Title("FAR_5")),
            ("amphibious-assault", Title("WUZI_2")),
            ("the-da-nang-thang", Title("WUZI_4")),
        ],
    },
    Strand {
        script: "SYND",
        starts: &[
            ("photo-opportunity", Title("SYND_1")),
            ("jizzy", Title("SYND_2")),
            ("t-bone-mendez", Title("FAR_2")),
            ("mike-toreno", Title("FAR_3")),
            ("outrider", Title("SYND_3")),
            ("ice-cold-killa", Title("SYND_4")),
            ("pier-69", Title("SYND_5")),
            ("torenos-last-flight", Title("SYND_6")),
            ("yay-ka-boom-boom", Title("SYND_7")),
        ],
    },
    Strand {
        script: "STEAL",
        starts: &[
            ("zeroing-in", Title("STEAL_1")),
            ("test-drive", Title("STEAL_2")),
            ("customs-fast-track", Title("STEAL_4")),
            ("puncture-wounds", Title("STEAL_5")),
        ],
    },
    Strand {
        script: "ZERO",
        starts: &[
            ("air-raid", Title("ZERO_1")),
            ("supply-lines", Title("ZERO_2")),
            ("new-model-army", Title("ZERO_4")),
        ],
    },
];

pub(super) const DESERT: &[Strand] = &[
    Strand {
        script: "DESERT",
        starts: &[
            ("monster", Title("DESERT1")),
            ("highjack", Title("DESERT2")),
            ("interdiction", Title("DESERT3")),
            ("verdant-meadows", Title("DESERT4")),
            ("n-o-e", Title("DESERT6")),
            ("stowaway", Title("DESERT9")),
            ("black-project", Title("DESERT8")),
            ("green-goo", Title("DESER10")),
        ],
    },
    Strand {
        script: "PSCH",
        starts: &[("learning-to-fly", Title("DESERT5"))],
    },
];

pub(super) const LAS_VENTURAS: &[Strand] = &[
    Strand {
        script: "CASINO",
        starts: &[
            ("fender-ketchup", Title("CASINO1")),
            ("explosive-situation", Title("CASEEN2")),
            ("youve-had-your-chips", Title("CASINO3")),
            ("don-peyote", Title("CASINO4")),
            ("intensive-care", Title("CASINO5")),
            ("the-meat-business", Title("CASINO6")),
            ("fish-in-a-barrel", Title("CASINO7")),
            ("freefall", Title("CASINO9")),
            ("saint-marks-bistro", Title("CASIN10")),
        ],
    },
    Strand {
        script: "VCRASH",
        starts: &[("misappropriation", Title("VCRASH1")), ("high-noon", Title("VCRASH2"))],
    },
    Strand {
        script: "DOC",
        starts: &[("madd-dogg", Title("DOC_2"))],
    },
    Strand {
        script: "HEIST",
        starts: &[
            ("architectural-espionage", Title("HEIST_1")),
            ("key-to-her-heart", Title("HEIST_3")),
            ("dam-and-blast", Title("HEIST_2")),
            ("cop-wheels", Title("HEIST_4")),
            ("up-up-and-away", Title("HEIST_5")),
            ("breaking-the-bank-at-caligulas", Title("HEIST_9")),
        ],
    },
];

pub(super) const RETURN: &[Strand] = &[
    Strand {
        script: "MANSION",
        starts: &[
            ("a-home-in-the-hills", Title("MAN_1")),
            ("vertical-bird", Title("MAN_2")),
            ("home-coming", Title("MAN_3")),
            ("cut-throat-business", Title("MAN_5")),
        ],
    },
    Strand {
        script: "GROVE",
        starts: &[("beat-down-on-b-dup", Title("GROVE_1")), ("grove-4-life", Title("GROVE_2"))],
    },
    Strand {
        script: "RIOT",
        starts: &[
            ("riot", Title("RIOT_1")),
            ("los-desperados", Title("RIOT_2")),
            ("end-of-the-line", Title("RIOT_4")),
        ],
    },
];

pub(super) const SCHOOLS: &[Strand] = &[
    Strand {
        script: "TRACE",
        starts: &[("driving-school", Title("FAR_1"))],
    },
    Strand {
        script: "BSCHOO",
        starts: &[("boat-school", OnFoot)],
    },
    Strand {
        script: "BIKES",
        starts: &[("bike-school", OnFoot)],
    },
];

/// The schools whose tests give medals. The pilot school is where its mission
/// starts, and has no point of its own.
pub(super) const SCHOOL_MEDALS: &[Strand] = &[
    Strand {
        script: "TRACE",
        starts: &[("driving-school", Title("FAR_1"))],
    },
    Strand {
        script: "PSCH",
        starts: &[("pilot-school", Title("DESERT5"))],
    },
    Strand {
        script: "BSCHOO",
        starts: &[("boat-school", OnFoot)],
    },
    Strand {
        script: "BIKES",
        starts: &[("bike-school", OnFoot)],
    },
];

/// Both triathlons share one record, so its item is at the start the script asks
/// about first.
pub(super) const TRIATHLONS: &[Strand] = &[Strand {
    script: "TRI",
    starts: &[("beat-the-cock", OnFoot)],
}];

/// A courier job starts with its vehicle: the bicycle of Los Santos, the
/// motorcycle of San Fierro or the scooter of Las Venturas.
pub(super) const ASSETS: &[Strand] = &[
    Strand {
        script: "TRUCKS",
        starts: &[("trucking", Title("TRUCK"))],
    },
    Strand {
        script: "QUARRYS",
        starts: &[("quarry", Title("QUARRY"))],
    },
    Strand {
        script: "VALET",
        starts: &[("valet-parking", OnFoot)],
    },
    Strand {
        script: "ODDVEH",
        starts: &[
            ("courier-los-santos", Vehicle(481)),
            ("courier-san-fierro", Vehicle(463)),
            ("courier-las-venturas", Vehicle(462)),
        ],
    },
];

pub(super) const CHALLENGES: &[Strand] = &[
    Strand {
        script: "BLOODR",
        starts: &[("bloodring", Title("STAD_04"))],
    },
    Strand {
        script: "KICKS",
        starts: &[("kickstart", Title("STAD_02"))],
    },
    Strand {
        script: "ODDVEH",
        starts: &[
            ("chiliad-challenge", Title("MOUNTN")),
            ("bmx-challenge", Title("BMX")),
            ("nrg-500-challenge", Title("NRG500")),
        ],
    },
];

/// The races that are first won in a mission or a stadium. The rest are in the
/// tournaments (`races`).
pub(super) const SINGLE_RACES: &[Strand] = &[
    Strand {
        script: "CESAR",
        starts: &[("high-stakes-low-rider", Title("CESAR_1"))],
    },
    Strand {
        script: "BCESAR",
        starts: &[("wu-zi-mu", Title("BCESAR4")), ("farewell-my-love", Title("BCES4_2"))],
    },
    Strand {
        script: "HOTR",
        starts: &[("8-track", Title("STAD_03"))],
    },
    Strand {
        script: "KICKS",
        starts: &[("dirt-track", Title("STAD_01"))],
    },
];

/// The start of every item that one of these scripts has a marker for. An item
/// whose marker is not found is left out, and the map names it.
pub(super) fn markers(scripts: &[Script], strands: &[Strand]) -> Vec<Marker>
{
    let mut markers = Vec::new();
    for strand in strands
    {
        for (id, sign) in strand.starts
        {
            let place = scripts.iter().find_map(|script| {
                return match sign
                {
                    Title(title) => titled_start(script, strand.script, title),
                    Vehicle(model) => vehicle_start(script, strand.script, *model),
                    OnFoot => start_on_foot(script, strand.script),
                };
            });
            markers.extend(place.map(|place| return Marker::new(*id, place)));
        }
    }
    return markers;
}

fn titled_start(script: &Script, name: &str, title: &str) -> Option<[f64; 2]>
{
    for calls in script.named(name, &[&SHOW_TITLE, &IS_NEAR, &IS_NEAR_ON_FOOT])
    {
        let mut place = None;
        for call in &calls
        {
            if !call.is(&SHOW_TITLE)
            {
                place = marker_place(script, call);
            }
            else if place.is_some() && is_title(call, title)
            {
                return place;
            }
        }
    }
    return None;
}

/// The first marker the script asks about after it asks for the vehicle.
fn vehicle_start(script: &Script, name: &str, model: i32) -> Option<[f64; 2]>
{
    let wanted = [&IS_IN_VEHICLE, &IS_NEAR, &IS_NEAR_ON_FOOT];
    return script.named(name, &wanted).iter().find_map(|calls| {
        let marker = calls
            .iter()
            .skip_while(|call| return call.arguments.get(1) != Some(&Argument::Integer(model)))
            .find(|call| return !call.is(&IS_IN_VEHICLE))?;
        return marker_place(script, marker);
    });
}

fn start_on_foot(script: &Script, name: &str) -> Option<[f64; 2]>
{
    return script
        .named(name, &[&IS_NEAR_ON_FOOT])
        .iter()
        .find_map(|calls| return marker_place(script, calls.first()?));
}

pub(super) fn is_title(call: &Call, title: &str) -> bool
{
    return matches!(call.arguments.first(), Some(Argument::Label(label)) if label == title);
}

/// The place a start marker stands at: the character comes first.
pub(super) fn marker_place(script: &Script, call: &Call) -> Option<[f64; 2]>
{
    let [x, y, _] = script.point(call, 1)?;
    return Some([x, y]);
}
